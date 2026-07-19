use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::value_objects::ScanSessionId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScanStatus {
    Running,
    Paused,
    Cancelled,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanStats {
    pub files_scanned: u64,
    pub directories_scanned: u64,
    pub bytes_scanned: u64,
    pub candidates_found: u64,
    pub reclaimable_bytes: u64,
    pub errors: u64,
    pub permission_denied: u64,
    pub symlinks_skipped: u64,
    pub network_paths_detected: u64,
    pub duration: Duration,
}

/// Marque un sous-arbre racine (premier niveau sous une racine de scan) comme entièrement traité,
/// permettant une reprise idempotente (docs/01-risques-cas-limites.md §7).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanCheckpoint {
    pub root: PathBuf,
    pub completed_subpaths: Vec<PathBuf>,
    pub saved_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanOptions {
    pub follow_symlinks: bool,
    pub respect_gitignore: bool,
    pub include_network_paths: bool,
    pub max_parallelism: Option<usize>,
    pub permanent_exclusions: Vec<PathBuf>,
    pub dry_run: bool,
    /// Phase 7 (docs/01-risques-cas-limites.md §7) : émet `ScanEvent::Checkpoint` par sous-arbre de
    /// premier niveau achevé. `false` par défaut — le parcours fusionné historique (Phase 1) reste le
    /// chemin par défaut, à débit inchangé ; activer ce champ bascule vers un parcours par bucket
    /// (docs/adr/0008) nécessaire pour rendre la reprise possible.
    pub enable_checkpointing: bool,
    /// Si `true`, `ScanWorkspaceUseCase` consulte `ScanCheckpointRepositoryPort` pour ces racines et
    /// saute les sous-arbres déjà marqués complets. Implique `enable_checkpointing`.
    pub resume: bool,
    /// Résolu en interne par `ScanWorkspaceUseCase` juste avant `FileSystemPort::scan` — jamais renseigné
    /// par l'appelant, jamais persisté (ni dans `AppConfig`, ni dans un fichier de reprise) : ce n'est pas
    /// une préférence utilisateur mais un plan de reprise propre à un appel de scan précis.
    #[serde(skip)]
    pub resume_completed_subpaths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSession {
    pub id: ScanSessionId,
    pub roots: Vec<PathBuf>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub status: ScanStatus,
    pub stats: ScanStats,
    pub checkpoints: Vec<ScanCheckpoint>,
    pub options: ScanOptions,
}
