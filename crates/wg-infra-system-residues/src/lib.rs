//! Adaptateur `SystemResidueDetectorPort` (mode System Plus, V3, docs/adr/0015). Périmètre volontairement
//! limité au démarrage (docs/11-roadmap-v3.md Phase 6, mission V3 §6) : Windows uniquement pour cette
//! première catégorie de preuve (dossiers `AppData` sans entrée de désinstallation correspondante) —
//! Linux/macOS renvoient une liste vide plutôt qu'une détection non vérifiée (`platform::fallback`).

use async_trait::async_trait;
use wg_domain::errors::DomainError;
use wg_domain::ports::{InstalledApplication, ResidueCandidateFolder, SystemResidueDetectorPort};

#[cfg(target_os = "windows")]
#[path = "platform/windows.rs"]
mod platform;

#[cfg(not(target_os = "windows"))]
#[path = "platform/fallback.rs"]
mod platform;

pub struct SystemResidueDetector;

impl Default for SystemResidueDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemResidueDetector {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl SystemResidueDetectorPort for SystemResidueDetector {
    async fn list_candidate_folders(&self) -> Result<Vec<ResidueCandidateFolder>, DomainError> {
        // Travail synchrone (accès registre/filesystem) déporté sur le pool bloquant de Tokio, jamais sur
        // le runtime async partagé — même principe que `wg-infra-config`/`wg-infra-history`.
        tokio::task::spawn_blocking(platform::list_candidate_folders)
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }

    async fn list_installed_applications(&self) -> Result<Vec<InstalledApplication>, DomainError> {
        tokio::task::spawn_blocking(platform::list_installed_applications)
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }
}
