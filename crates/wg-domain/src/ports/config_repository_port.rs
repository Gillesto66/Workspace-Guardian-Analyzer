use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::entities::ScanOptions;
use crate::errors::DomainError;

/// Configuration persistée de l'application (Phase 6, `wg-infra-config`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    pub default_scan_options: ScanOptions,
    /// Chemins marqués favoris par l'utilisateur (doc 02 §7, feature `results`) — persistés ici plutôt
    /// que dans `CleanupCandidate` (recalculé à chaque scan) pour survivre d'une session à l'autre.
    pub favorites: Vec<PathBuf>,
}

pub trait ConfigRepositoryPort: Send + Sync {
    fn load(&self) -> Result<AppConfig, DomainError>;
    fn save(&self, config: &AppConfig) -> Result<(), DomainError>;
}
