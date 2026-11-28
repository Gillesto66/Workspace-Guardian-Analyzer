//! Adaptateur `HistoryRepositoryPort` (docs/06-roadmap.md Phase 4) : persistance JSON Lines — une
//! `CleanupHistoryEntry` par ligne, l'ordre du fichier étant l'ordre chronologique d'ajout. Le modèle de
//! domaine (docs/04-modele-donnees.md §8) porte déjà `disk_usage_before`/`disk_usage_after` par entrée :
//! la comparaison avant/après consiste à lire ces deux champs, aucune logique supplémentaire n'est requise
//! côté persistance.
//!
//! Une ligne individuellement corrompue (ex. écriture interrompue par un crash) est ignorée avec un
//! avertissement plutôt que de faire échouer la lecture de tout l'historique — même stratégie de
//! résilience que `wg-infra-rules::yaml_loader` pour les règles utilisateur.

mod toolkit_journal;

pub use toolkit_journal::JsonlToolkitJournal;

use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use wg_domain::errors::DomainError;
use wg_domain::ports::{CleanupHistoryEntry, HistoryFilter, HistoryRepositoryPort};

pub struct JsonlHistoryRepository {
    file_path: PathBuf,
    write_lock: Mutex<()>,
}

impl JsonlHistoryRepository {
    pub fn new(file_path: PathBuf) -> Self {
        Self {
            file_path,
            write_lock: Mutex::new(()),
        }
    }
}

impl HistoryRepositoryPort for JsonlHistoryRepository {
    fn record(&self, entry: &CleanupHistoryEntry) -> Result<(), DomainError> {
        let line = serde_json::to_string(entry)
            .map_err(|error| DomainError::Unexpected(error.to_string()))?;

        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| DomainError::Unexpected("verrou d'historique empoisonné".to_string()))?;

        if let Some(parent) = self.file_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|error| DomainError::Io {
                    path: parent.to_path_buf(),
                    message: error.to_string(),
                })?;
            }
        }

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file_path)
            .map_err(|error| DomainError::Io {
                path: self.file_path.clone(),
                message: error.to_string(),
            })?;

        writeln!(file, "{line}").map_err(|error| DomainError::Io {
            path: self.file_path.clone(),
            message: error.to_string(),
        })
    }

    fn list(&self, filter: &HistoryFilter) -> Result<Vec<CleanupHistoryEntry>, DomainError> {
        if !self.file_path.exists() {
            return Ok(Vec::new());
        }

        let file = std::fs::File::open(&self.file_path).map_err(|error| DomainError::Io {
            path: self.file_path.clone(),
            message: error.to_string(),
        })?;
        let reader = BufReader::new(file);

        let mut entries = Vec::new();
        for (line_number, line) in reader.lines().enumerate() {
            let line = line.map_err(|error| DomainError::Io {
                path: self.file_path.clone(),
                message: error.to_string(),
            })?;
            if line.trim().is_empty() {
                continue;
            }

            match serde_json::from_str::<CleanupHistoryEntry>(&line) {
                Ok(entry) if matches_filter(&entry, filter) => entries.push(entry),
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(
                        path = %self.file_path.display(),
                        line = line_number + 1,
                        %error,
                        "entrée d'historique corrompue ignorée"
                    );
                }
            }
        }

        Ok(entries)
    }
}

fn matches_filter(entry: &CleanupHistoryEntry, filter: &HistoryFilter) -> bool {
    match &filter.session_id {
        Some(session_id) => &entry.session_id == session_id,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use uuid::Uuid;

    use wg_domain::entities::CandidateOrigin;
    use wg_domain::value_objects::{FileSize, ScanSessionId};

    use super::*;

    fn sample_entry(session_id: ScanSessionId) -> CleanupHistoryEntry {
        CleanupHistoryEntry {
            id: Uuid::new_v4(),
            session_id,
            executed_at: Utc::now(),
            dry_run: false,
            items: vec![wg_domain::ports::CleanupHistoryItem {
                path: PathBuf::from("/workspace/demo/node_modules"),
                size: FileSize::bytes(200_000_000),
                origin: CandidateOrigin::EcosystemRule {
                    ecosystem_id: "nodejs".to_string(),
                    trigger_file: PathBuf::from("/workspace/demo/package.json"),
                    rule_target_id: "node_modules".to_string(),
                },
                outcome: wg_domain::ports::CleanupOutcome::MovedToTrash,
            }],
            total_reclaimed: FileSize::bytes(200_000_000),
            disk_usage_before: FileSize::bytes(1_000_000_000),
            disk_usage_after: Some(FileSize::bytes(800_000_000)),
        }
    }

    #[test]
    fn recording_then_listing_round_trips_an_entry() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonlHistoryRepository::new(dir.path().join("history.jsonl"));
        let session_id = ScanSessionId::new();
        let entry = sample_entry(session_id);

        repo.record(&entry).expect("record must succeed");
        let listed = repo
            .list(&HistoryFilter::default())
            .expect("list must succeed");

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, entry.id);
        assert_eq!(listed[0].disk_usage_before, entry.disk_usage_before);
        assert_eq!(listed[0].disk_usage_after, entry.disk_usage_after);
    }

    #[test]
    fn listing_a_missing_file_returns_an_empty_history_without_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonlHistoryRepository::new(dir.path().join("does-not-exist.jsonl"));

        let listed = repo
            .list(&HistoryFilter::default())
            .expect("list must succeed even without a file yet");

        assert!(listed.is_empty());
    }

    #[test]
    fn each_entry_is_recorded_on_its_own_line_in_append_order() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("history.jsonl");
        let repo = JsonlHistoryRepository::new(path.clone());

        let first = sample_entry(ScanSessionId::new());
        let second = sample_entry(ScanSessionId::new());
        repo.record(&first).expect("record must succeed");
        repo.record(&second).expect("record must succeed");

        let raw = std::fs::read_to_string(&path).expect("file must exist");
        let lines: Vec<&str> = raw.lines().collect();
        assert_eq!(lines.len(), 2);

        let listed = repo
            .list(&HistoryFilter::default())
            .expect("list must succeed");
        assert_eq!(listed[0].id, first.id);
        assert_eq!(listed[1].id, second.id);
    }

    #[test]
    fn listing_filters_by_session_id() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonlHistoryRepository::new(dir.path().join("history.jsonl"));

        let wanted_session = ScanSessionId::new();
        let other_session = ScanSessionId::new();
        let wanted_entry = sample_entry(wanted_session);
        repo.record(&wanted_entry).expect("record must succeed");
        repo.record(&sample_entry(other_session))
            .expect("record must succeed");

        let listed = repo
            .list(&HistoryFilter {
                session_id: Some(wanted_session),
            })
            .expect("list must succeed");

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, wanted_entry.id);
    }

    #[test]
    fn a_corrupted_line_is_skipped_without_failing_the_whole_read() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("history.jsonl");
        let repo = JsonlHistoryRepository::new(path.clone());

        let valid_entry = sample_entry(ScanSessionId::new());
        repo.record(&valid_entry).expect("record must succeed");

        let mut file = OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("file must exist");
        writeln!(file, "{{not valid json").expect("write must succeed");
        drop(file);

        let listed = repo
            .list(&HistoryFilter::default())
            .expect("list must succeed despite the corrupted trailing line");

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, valid_entry.id);
    }

    #[test]
    fn concurrent_writes_never_interleave_into_a_malformed_line() {
        use std::sync::Arc;
        use std::thread;

        let dir = tempfile::tempdir().expect("tempdir");
        let repo = Arc::new(JsonlHistoryRepository::new(
            dir.path().join("history.jsonl"),
        ));

        let handles: Vec<_> = (0..8)
            .map(|_| {
                let repo = Arc::clone(&repo);
                thread::spawn(move || {
                    repo.record(&sample_entry(ScanSessionId::new()))
                        .expect("record must succeed");
                })
            })
            .collect();
        for handle in handles {
            handle.join().expect("writer thread must not panic");
        }

        let listed = repo
            .list(&HistoryFilter::default())
            .expect("list must succeed");
        assert_eq!(listed.len(), 8);
    }
}
