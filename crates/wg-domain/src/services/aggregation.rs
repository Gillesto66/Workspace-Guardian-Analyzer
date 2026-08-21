//! Agrégateur d'événements de scan (docs/04-modele-donnees.md §1) : ne matérialise jamais l'arbre
//! complet, seulement des agrégats bornés — les statistiques courantes et un "Top-N" des plus gros
//! candidats. Logique pure, sans I/O, donc testable unitairement sans `tempfile`.

use crate::entities::{CleanupCandidate, ScanCheckpoint, ScanStats};
use crate::events::ScanEvent;

pub struct ScanAggregator {
    stats: ScanStats,
    top_candidates: Vec<CleanupCandidate>,
    top_n: usize,
    checkpoints: Vec<ScanCheckpoint>,
}

impl ScanAggregator {
    pub fn new(top_n: usize) -> Self {
        Self {
            stats: ScanStats::default(),
            top_candidates: Vec::new(),
            top_n,
            checkpoints: Vec::new(),
        }
    }

    /// Consomme un événement au fil de l'eau. Idempotent pour les événements `Progress`/`Completed`
    /// (ils remplacent l'état courant plutôt que de le cumuler), ce qui garantit qu'un événement rejoué
    /// après une reprise ne double jamais les totaux (docs/07-tests-acceptation.md §2).
    pub fn apply(&mut self, event: &ScanEvent) {
        match event {
            ScanEvent::Progress(stats) | ScanEvent::Completed(stats) => {
                self.stats = stats.clone();
            }
            ScanEvent::Cancelled { partial_stats, .. } => {
                self.stats = partial_stats.clone();
            }
            ScanEvent::CandidateFound(candidate) => {
                self.insert_candidate(candidate.clone());
            }
            ScanEvent::Checkpoint(checkpoint) => {
                self.checkpoints.push(checkpoint.clone());
            }
            _ => {}
        }
    }

    /// Points de reprise observés durant ce scan (Phase 7) — reportés tels quels sur `ScanSession`.
    pub fn checkpoints(&self) -> &[ScanCheckpoint] {
        &self.checkpoints
    }

    fn insert_candidate(&mut self, candidate: CleanupCandidate) {
        let position = self
            .top_candidates
            .binary_search_by(|existing| candidate.size.cmp(&existing.size))
            .unwrap_or_else(|index| index);
        self.top_candidates.insert(position, candidate);
        self.top_candidates.truncate(self.top_n);
    }

    pub fn stats(&self) -> &ScanStats {
        &self.stats
    }

    pub fn top_candidates(&self) -> &[CleanupCandidate] {
        &self.top_candidates
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use super::*;
    use crate::entities::{CandidateKind, CandidateOrigin, CleanupCategory};
    use crate::value_objects::{CandidateId, Confidence, FileSize, RiskLevel};

    fn candidate(size_bytes: u64) -> CleanupCandidate {
        CleanupCandidate {
            id: CandidateId::new(),
            path: PathBuf::from("/workspace/node_modules"),
            kind: CandidateKind::Directory,
            size: FileSize::bytes(size_bytes),
            origin: CandidateOrigin::RawSizeAggregate,
            risk: RiskLevel::HighRisk,
            confidence: Confidence::new(0.0),
            category: CleanupCategory::Other,
            last_modified: SystemTime::now(),
            description: "test".into(),
            is_excluded_permanently: false,
            is_favorite: false,
        }
    }

    #[test]
    fn replaying_the_same_progress_event_does_not_double_totals() {
        let mut aggregator = ScanAggregator::new(10);
        let stats = ScanStats {
            files_scanned: 42,
            ..Default::default()
        };
        let event = ScanEvent::Progress(stats.clone());

        aggregator.apply(&event);
        aggregator.apply(&event);

        assert_eq!(aggregator.stats().files_scanned, 42);
    }

    #[test]
    fn keeps_only_the_n_largest_candidates_sorted_descending() {
        let mut aggregator = ScanAggregator::new(2);

        for size in [10, 100, 50] {
            aggregator.apply(&ScanEvent::CandidateFound(candidate(size)));
        }

        let sizes: Vec<u64> = aggregator
            .top_candidates()
            .iter()
            .map(|c| c.size.0)
            .collect();
        assert_eq!(sizes, vec![100, 50]);
    }
}
