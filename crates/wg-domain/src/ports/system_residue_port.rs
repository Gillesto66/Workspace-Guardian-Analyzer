use std::path::PathBuf;
use std::time::SystemTime;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::errors::DomainError;
use crate::value_objects::FileSize;

/// Dossier candidat énuméré par l'adaptateur (ex. sous-dossiers d'AppData sur Windows) — énumération brute,
/// aucune classification à ce stade (V3 System Plus, docs/adr/0015).
#[derive(Debug, Clone, PartialEq)]
pub struct ResidueCandidateFolder {
    pub path: PathBuf,
    pub size: FileSize,
    pub last_modified: SystemTime,
}

/// Application actuellement installée, source de preuve pour la classification (mission V3 §9 — "chercher
/// des preuves avant classification").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstalledApplication {
    pub display_name: String,
    pub install_location: Option<PathBuf>,
}

/// Surface d'I/O du mode System Plus (V3, docs/adr/0015) : deux énumérations brutes, jamais de
/// classification ici — la mise en correspondance (preuve croisée) reste une logique pure du domaine
/// (`services::system_residues::cross_reference`), testable sans I/O, au même titre que `rules_engine`.
#[async_trait]
pub trait SystemResidueDetectorPort: Send + Sync {
    async fn list_candidate_folders(&self) -> Result<Vec<ResidueCandidateFolder>, DomainError>;

    async fn list_installed_applications(&self) -> Result<Vec<InstalledApplication>, DomainError>;
}
