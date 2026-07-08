use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::entities::ScanCheckpoint;
use crate::errors::DomainError;

/// État de reprise persisté pour un jeu de racines de scan donné (Phase 7, `wg-infra-checkpoint`).
/// Contrairement à `HistoryRepositoryPort` (accumulation permanente), cet état est éphémère : il doit être
/// supprimé (`clear`) dès qu'un scan sur ces racines se termine avec succès, pour ne jamais accumuler
/// indéfiniment des points de reprise obsolètes (docs/01-risques-cas-limites.md §7).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanCheckpointState {
    pub roots: Vec<PathBuf>,
    pub checkpoints: Vec<ScanCheckpoint>,
    pub saved_at: DateTime<Utc>,
}

/// Persistance de l'état de reprise (Phase 7, `wg-infra-checkpoint`).
pub trait ScanCheckpointRepositoryPort: Send + Sync {
    fn save(&self, state: &ScanCheckpointState) -> Result<(), DomainError>;
    /// Clé de recherche = le jeu de racines lui-même, pas un identifiant de session : un redémarrage
    /// après une panne ne connaît que les racines qu'on lui redonne à scanner, jamais l'identifiant de
    /// session de la tentative précédente.
    fn find_for_roots(&self, roots: &[PathBuf])
        -> Result<Option<ScanCheckpointState>, DomainError>;
    fn clear(&self, roots: &[PathBuf]) -> Result<(), DomainError>;
}
