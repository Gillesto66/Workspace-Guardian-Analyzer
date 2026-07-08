use std::path::{Path, PathBuf};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::errors::DomainError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashReceipt {
    pub moved_paths: Vec<PathBuf>,
    pub moved_at: DateTime<Utc>,
}

/// Adaptateur de suppression sécurisée (docs/02-architecture.md §9, Phase 6). Défini dès la Phase 0 aux
/// côtés de `FileSystemPort` car les deux forment ensemble l'intégralité de la surface d'écriture
/// disque (docs/04-modele-donnees.md §7) ; son implémentation concrète (`wg-infra-trash`) arrive en
/// Phase 6.
#[async_trait]
pub trait TrashPort: Send + Sync {
    fn is_available_for(&self, path: &Path) -> bool;
    async fn move_to_trash(&self, paths: &[PathBuf]) -> Result<TrashReceipt, DomainError>;
    async fn delete_permanently(&self, paths: &[PathBuf]) -> Result<(), DomainError>;
}
