//! Politique « Libérer de la RAM » (autorisations, seuil, applications en veille) dans un fichier JSON
//! partagé par la CLI et l'application de bureau.

use std::path::{Path, PathBuf};

use wg_domain::errors::DomainError;
use wg_domain::ports::MemoryPolicyPort;
use wg_domain::toolkit::memory::MemoryPolicy;

pub struct JsonMemoryPolicy {
    path: PathBuf,
}

impl JsonMemoryPolicy {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn default_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
            .map(|dirs| dirs.data_dir().join("memory-policy.json"))
    }
}

impl MemoryPolicyPort for JsonMemoryPolicy {
    fn load(&self) -> Result<MemoryPolicy, DomainError> {
        let contents = match std::fs::read_to_string(&self.path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(MemoryPolicy::default())
            }
            Err(error) => return Err(io_error(&self.path, &error)),
        };
        // Un fichier illisible revient aux valeurs par défaut, les plus prudentes : surveillance coupée,
        // aucune application autorisée en automatique.
        Ok(serde_json::from_str(&contents).unwrap_or_else(|error| {
            tracing::warn!(path = %self.path.display(), %error, "politique mémoire illisible");
            MemoryPolicy::default()
        }))
    }

    /// Écriture dans un fichier voisin puis renommage : une coupure ne laisse jamais un fichier tronqué,
    /// qui ferait oublier les applications gelées.
    fn save(&self, policy: &MemoryPolicy) -> Result<(), DomainError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| io_error(parent, &error))?;
        }
        let json = serde_json::to_string_pretty(policy)
            .map_err(|error| DomainError::Unexpected(error.to_string()))?;
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temporary, json).map_err(|error| io_error(&temporary, &error))?;
        std::fs::rename(&temporary, &self.path).map_err(|error| io_error(&self.path, &error))
    }
}

fn io_error(path: &Path, error: &std::io::Error) -> DomainError {
    DomainError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use wg_domain::toolkit::memory::AutoPermission;

    use super::*;

    #[test]
    fn round_trips_and_defaults_when_missing_or_corrupted() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/memory-policy.json");
        let store = JsonMemoryPolicy::new(path.clone());
        assert_eq!(store.load().unwrap(), MemoryPolicy::default());

        let mut policy = MemoryPolicy::default();
        policy
            .permissions
            .insert("chrome.exe".to_string(), AutoPermission::Always);
        store.save(&policy).unwrap();
        assert_eq!(store.load().unwrap(), policy);

        std::fs::write(&path, "{").unwrap();
        assert_eq!(store.load().unwrap(), MemoryPolicy::default());
    }
}
