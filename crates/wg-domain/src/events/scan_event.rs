use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::entities::{CleanupCandidate, ScanCheckpoint, ScanStats};
use crate::value_objects::ScanSessionId;

/// Le "contrat" du moteur de scan (docs/04-modele-donnees.md §6) : un flux consommé au fil de l'eau,
/// jamais un arbre complet matérialisé en mémoire.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScanEvent {
    Started {
        session_id: ScanSessionId,
        roots: Vec<PathBuf>,
    },
    DirectoryEntered {
        path: PathBuf,
    },
    EcosystemDetected {
        root: PathBuf,
        ecosystem_id: String,
        trigger_file: PathBuf,
    },
    CandidateFound(CleanupCandidate),
    Progress(ScanStats),
    Warning(ScanWarning),
    Checkpoint(ScanCheckpoint),
    Completed(ScanStats),
    Cancelled {
        at: DateTime<Utc>,
        partial_stats: ScanStats,
    },
    Failed {
        error: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScanWarning {
    PermissionDenied { path: PathBuf },
    SymlinkCycleDetected { path: PathBuf },
    NetworkFilesystemDetected { path: PathBuf },
    IoError { path: PathBuf, message: String },
    LockedFile { path: PathBuf },
}
