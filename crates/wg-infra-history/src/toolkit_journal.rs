//! Adaptateur `ToolkitJournalPort` : journal JSON Lines des actions de la boîte à outils PC (réglages,
//! vidages, maintenance…), fichier distinct de l'historique des nettoyages de workspace pour ne jamais
//! mélanger deux modèles de données. Même stratégie de résilience que [`crate::JsonlHistoryRepository`] :
//! une ligne corrompue est ignorée avec un avertissement.

use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use wg_domain::errors::DomainError;
use wg_domain::ports::ToolkitJournalPort;
use wg_domain::toolkit::journal::ToolkitJournalEntry;

pub struct JsonlToolkitJournal {
    file_path: PathBuf,
    write_lock: Mutex<()>,
}

impl JsonlToolkitJournal {
    pub fn new(file_path: PathBuf) -> Self {
        Self {
            file_path,
            write_lock: Mutex::new(()),
        }
    }

    /// `toolkit-journal.jsonl` dans le répertoire de données de l'application — le même fichier pour la CLI
    /// et l'application desktop, qui partagent ainsi l'historique des réglages à restaurer.
    pub fn default_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
            .map(|dirs| dirs.data_dir().join("toolkit-journal.jsonl"))
    }

    fn io_error(&self, error: std::io::Error) -> DomainError {
        DomainError::Io {
            path: self.file_path.clone(),
            message: error.to_string(),
        }
    }
}

impl ToolkitJournalPort for JsonlToolkitJournal {
    fn record(&self, entry: &ToolkitJournalEntry) -> Result<(), DomainError> {
        let line = serde_json::to_string(entry)
            .map_err(|error| DomainError::Unexpected(error.to_string()))?;
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| DomainError::Unexpected("verrou du journal empoisonné".to_string()))?;
        if let Some(parent) = self.file_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|error| self.io_error(error))?;
            }
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file_path)
            .map_err(|error| self.io_error(error))?;
        writeln!(file, "{line}").map_err(|error| self.io_error(error))
    }

    fn list(&self) -> Result<Vec<ToolkitJournalEntry>, DomainError> {
        if !self.file_path.exists() {
            return Ok(Vec::new());
        }
        let file = std::fs::File::open(&self.file_path).map_err(|error| self.io_error(error))?;
        let mut entries = Vec::new();
        for (line_number, line) in BufReader::new(file).lines().enumerate() {
            let line = line.map_err(|error| self.io_error(error))?;
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<ToolkitJournalEntry>(&line) {
                Ok(entry) => entries.push(entry),
                Err(error) => tracing::warn!(
                    path = %self.file_path.display(),
                    line = line_number + 1,
                    %error,
                    "entrée de journal corrompue ignorée"
                ),
            }
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use wg_domain::toolkit::journal::ToolkitOperationKind;

    use super::*;

    #[test]
    fn appends_and_reads_back_in_order_skipping_corrupted_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/toolkit-journal.jsonl");
        let journal = JsonlToolkitJournal::new(path.clone());

        let first = ToolkitJournalEntry::new(ToolkitOperationKind::Tweak, "a", String::new(), true)
            .with_restore_data("[]".to_string());
        journal.record(&first).unwrap();
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .and_then(|mut file| writeln!(file, "{{pas du json"))
            .unwrap();
        let second =
            ToolkitJournalEntry::new(ToolkitOperationKind::SpaceReclaim, "b", String::new(), true)
                .with_freed_bytes(42);
        journal.record(&second).unwrap();

        let entries = journal.list().unwrap();
        assert_eq!(entries, vec![first, second]);
    }

    #[test]
    fn a_missing_file_is_an_empty_journal() {
        let dir = tempfile::tempdir().unwrap();
        let journal = JsonlToolkitJournal::new(dir.path().join("absent.jsonl"));
        assert!(journal.list().unwrap().is_empty());
    }
}
