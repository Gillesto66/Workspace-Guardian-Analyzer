//! Adaptateur `ConfigRepositoryPort` (docs/06-roadmap.md Phase 6) : persistance JSON d'un fichier unique,
//! à l'emplacement standard de configuration de l'OS (`directories::ProjectDirs`). Un fichier absent
//! signifie "configuration par défaut", jamais une erreur — même stratégie de résilience que
//! `wg-infra-rules`/`wg-infra-history` pour les fichiers utilisateur optionnels.

use std::path::PathBuf;

use wg_domain::errors::DomainError;
use wg_domain::ports::{AppConfig, ConfigRepositoryPort};

pub struct JsonConfigRepository {
    config_path: PathBuf,
}

impl JsonConfigRepository {
    pub fn new(config_path: PathBuf) -> Self {
        Self { config_path }
    }

    /// Résout l'emplacement standard par OS : `~/.config/workspace-guardian/config.json` (Linux),
    /// `%APPDATA%/workspace-guardian/config.json` (Windows), `~/Library/Application Support/...` (macOS).
    /// `None` si le répertoire de configuration ne peut pas être résolu sur cette plateforme.
    pub fn default_config_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
            .map(|dirs| dirs.config_dir().join("config.json"))
    }
}

impl ConfigRepositoryPort for JsonConfigRepository {
    fn load(&self) -> Result<AppConfig, DomainError> {
        if !self.config_path.exists() {
            return Ok(AppConfig::default());
        }

        let contents =
            std::fs::read_to_string(&self.config_path).map_err(|error| DomainError::Io {
                path: self.config_path.clone(),
                message: error.to_string(),
            })?;

        serde_json::from_str(&contents).map_err(|error| DomainError::Unexpected(error.to_string()))
    }

    fn save(&self, config: &AppConfig) -> Result<(), DomainError> {
        if let Some(parent) = self.config_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|error| DomainError::Io {
                    path: parent.to_path_buf(),
                    message: error.to_string(),
                })?;
            }
        }

        let json = serde_json::to_string_pretty(config)
            .map_err(|error| DomainError::Unexpected(error.to_string()))?;

        std::fs::write(&self.config_path, json).map_err(|error| DomainError::Io {
            path: self.config_path.clone(),
            message: error.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use wg_domain::entities::ScanOptions;

    use super::*;

    #[test]
    fn loading_without_a_file_returns_the_default_configuration() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonConfigRepository::new(dir.path().join("config.json"));

        let config = repo
            .load()
            .expect("load must succeed even without a file yet");

        assert!(config.favorites.is_empty());
        assert!(config.default_scan_options.permanent_exclusions.is_empty());
    }

    #[test]
    fn saving_then_loading_round_trips_the_configuration() {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = JsonConfigRepository::new(dir.path().join("nested/config.json"));

        let config = AppConfig {
            default_scan_options: ScanOptions {
                permanent_exclusions: vec![PathBuf::from("/workspace/demo/.git")],
                ..ScanOptions::default()
            },
            favorites: vec![PathBuf::from("/workspace/demo/important")],
            ..AppConfig::default()
        };

        repo.save(&config).expect("save must succeed");
        let loaded = repo.load().expect("load must succeed");

        assert_eq!(loaded.favorites, config.favorites);
        assert_eq!(
            loaded.default_scan_options.permanent_exclusions,
            config.default_scan_options.permanent_exclusions
        );
    }

    #[test]
    fn save_creates_missing_parent_directories() {
        let dir = tempfile::tempdir().expect("tempdir");
        let nested_path = dir.path().join("a/b/c/config.json");
        let repo = JsonConfigRepository::new(nested_path.clone());

        repo.save(&AppConfig::default()).expect("save must succeed");

        assert!(nested_path.exists());
    }

    #[test]
    fn loading_malformed_json_reports_an_error_without_panicking() {
        let dir = tempfile::tempdir().expect("tempdir");
        let config_path = dir.path().join("config.json");
        std::fs::write(&config_path, "{not valid json").expect("write");
        let repo = JsonConfigRepository::new(config_path);

        let result = repo.load();

        assert!(result.is_err());
    }

    #[test]
    fn default_config_path_ends_with_config_json_when_resolvable() {
        if let Some(path) = JsonConfigRepository::default_config_path() {
            assert_eq!(
                path.file_name().and_then(|name| name.to_str()),
                Some("config.json")
            );
        }
    }
}
