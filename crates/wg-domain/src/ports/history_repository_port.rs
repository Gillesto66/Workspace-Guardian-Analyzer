use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::entities::CandidateOrigin;
use crate::errors::DomainError;
use crate::value_objects::{FileSize, ScanSessionId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CleanupOutcome {
    MovedToTrash,
    DeletedPermanently,
    Failed {
        reason: String,
    },
    /// Le candidat avait changé depuis le scan (docs/01-risques-cas-limites.md §8).
    SkippedStateChanged,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupHistoryItem {
    pub path: PathBuf,
    pub size: FileSize,
    pub origin: CandidateOrigin,
    pub outcome: CleanupOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupHistoryEntry {
    pub id: Uuid,
    pub session_id: ScanSessionId,
    pub executed_at: DateTime<Utc>,
    pub dry_run: bool,
    pub items: Vec<CleanupHistoryItem>,
    pub total_reclaimed: FileSize,
    pub disk_usage_before: FileSize,
    pub disk_usage_after: Option<FileSize>,
}

#[derive(Debug, Clone, Default)]
pub struct HistoryFilter {
    pub session_id: Option<ScanSessionId>,
}

/// Historique persistant des nettoyages (Phase 4+, `wg-infra-history`, format JSON Lines).
pub trait HistoryRepositoryPort: Send + Sync {
    fn record(&self, entry: &CleanupHistoryEntry) -> Result<(), DomainError>;
    fn list(&self, filter: &HistoryFilter) -> Result<Vec<CleanupHistoryEntry>, DomainError>;
}
