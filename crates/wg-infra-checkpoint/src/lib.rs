//! Adaptateur `ScanCheckpointRepositoryPort` (docs/06-roadmap.md Phase 7) : persistance JSON d'un état de
//! reprise éphémère, un fichier par combinaison de racines de scan (nommé par un hash stable des racines
//! triées, pour que deux scans sur des racines différentes ne se marchent jamais dessus). Un fichier absent
//! signifie "aucune reprise possible pour ces racines", jamais une erreur — même convention de résilience
//! que `wg-infra-config`/`wg-infra-history` pour les fichiers utilisateur optionnels.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use wg_domain::errors::DomainError;
use wg_domain::ports::{ScanCheckpointRepositoryPort, ScanCheckpointState};

pub struct JsonCheckpointRepository {
    checkpoints_dir: PathBuf,
}

impl JsonCheckpointRepository {
    pub fn new(checkpoints_dir: PathBuf) -> Self {
        Self { checkpoints_dir }
    }

    /// Emplacement standard par OS (`directories::ProjectDirs`), même racine applicative que
    /// `JsonConfigRepository::default_config_path`, sous-répertoire dédié aux points de reprise.
    pub fn default_checkpoints_dir() -> Option<PathBuf> {
        directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
            .map(|dirs| dirs.data_dir().join("checkpoints"))
    }

    fn file_path_for(&self, roots: &[PathBuf]) -> PathBuf {
        self.checkpoints_dir
            .join(format!("{:016x}.json", roots_key(roots)))
    }
}

/// Hash stable des racines triées : l'ordre dans lequel l'appelant fournit les racines ne doit pas changer
/// la clé de reprise (un scan sur `[a, b]` et un scan sur `[b, a]` sont la même intention de reprise).
fn roots_key(roots: &[PathBuf]) -> u64 {
    let mut sorted: Vec<&PathBuf> = roots.iter().collect();
    sorted.sort();

    let mut hasher = DefaultHasher::new();
    for root in sorted {
        root.hash(&mut hasher);
    }
    hasher.finish()
}

impl ScanCheckpointRepositoryPort for JsonCheckpointRepository {
    fn save(&self, state: &ScanCheckpointState) -> Result<(), DomainError> {
        let path = self.file_path_for(&state.roots);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| DomainError::Io {
                path: parent.to_path_buf(),
                message: error.to_string(),
            })?;
        }

        let json = serde_json::to_string_pretty(state)
            .map_err(|error| DomainError::Unexpected(error.to_string()))?;

        std::fs::write(&path, json).map_err(|error| DomainError::Io {
            path,
            message: error.to_string(),
        })
    }

    fn find_for_roots(
        &self,
        roots: &[PathBuf],
    ) -> Result<Option<ScanCheckpointState>, DomainError> {
        let path = self.file_path_for(roots);
        if !path.exists() {
            return Ok(None);
        }

        let contents = std::fs::read_to_string(&path).map_err(|error| DomainError::Io {
            path: path.clone(),
            message: error.to_string(),
        })?;

        serde_json::from_str(&contents)
            .map(Some)
            .map_err(|error| DomainError::Unexpected(error.to_string()))
    }

    fn clear(&self, roots: &[PathBuf]) -> Result<(), DomainError> {
        let path = self.file_path_for(roots);
        if !path.exists() {
            return Ok(());
        }
        std::fs::remove_file(&path).map_err(|error| DomainError::Io {
            path,
            message: error.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use wg_domain::entities::ScanCheckpoint;

    use super::*;

    fn sample_state(roots: Vec<PathBuf>) -> ScanCheckpointState {
        ScanCheckpointState {
            roots: roots.clone(),
            checkpoints: vec![ScanCheckpoint {
                root: roots[0].clone(),
                completed_subpaths: vec![roots[0].join("node_modules")],
                saved_at: Utc::now(),
            }],
            saved_at: Utc::now(),
        }
    }

    #[test]
    fn finding_without_a_prior_save_returns_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonCheckpointRepository::new(dir.path().to_path_buf());

        let found = repo
            .find_for_roots(&[PathBuf::from("/workspace/demo")])
            .expect("find must succeed even without a file yet");

        assert!(found.is_none());
    }

    #[test]
    fn saving_then_finding_round_trips_the_state() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonCheckpointRepository::new(dir.path().to_path_buf());
        let roots = vec![PathBuf::from("/workspace/demo")];
        let state = sample_state(roots.clone());

        repo.save(&state).expect("save must succeed");
        let found = repo
            .find_for_roots(&roots)
            .expect("find must succeed")
            .expect("a prior state must be found");

        assert_eq!(found.roots, state.roots);
        assert_eq!(found.checkpoints.len(), 1);
    }

    #[test]
    fn root_order_does_not_change_the_lookup_key() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonCheckpointRepository::new(dir.path().to_path_buf());
        let roots = vec![PathBuf::from("/workspace/a"), PathBuf::from("/workspace/b")];
        repo.save(&sample_state(roots.clone()))
            .expect("save must succeed");

        let reversed = vec![roots[1].clone(), roots[0].clone()];
        let found = repo.find_for_roots(&reversed).expect("find must succeed");

        assert!(found.is_some());
    }

    #[test]
    fn different_root_sets_never_collide() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonCheckpointRepository::new(dir.path().to_path_buf());
        repo.save(&sample_state(vec![PathBuf::from("/workspace/a")]))
            .expect("save must succeed");

        let found = repo
            .find_for_roots(&[PathBuf::from("/workspace/other")])
            .expect("find must succeed");

        assert!(found.is_none());
    }

    #[test]
    fn clearing_removes_the_state() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonCheckpointRepository::new(dir.path().to_path_buf());
        let roots = vec![PathBuf::from("/workspace/demo")];
        repo.save(&sample_state(roots.clone()))
            .expect("save must succeed");

        repo.clear(&roots).expect("clear must succeed");
        let found = repo.find_for_roots(&roots).expect("find must succeed");

        assert!(found.is_none());
    }

    #[test]
    fn clearing_a_missing_state_is_not_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonCheckpointRepository::new(dir.path().to_path_buf());

        repo.clear(&[PathBuf::from("/workspace/never-scanned")])
            .expect("clear must succeed even without a prior file");
    }

    #[test]
    fn default_checkpoints_dir_ends_with_checkpoints_when_resolvable() {
        if let Some(path) = JsonCheckpointRepository::default_checkpoints_dir() {
            assert_eq!(
                path.file_name().and_then(|name| name.to_str()),
                Some("checkpoints")
            );
        }
    }
}
