//! Agrégateur d'événements de scan (docs/04-modele-donnees.md §1) : ne matérialise jamais l'arbre
//! complet, seulement des agrégats bornés — les statistiques courantes et un "Top-N" des plus gros
//! candidats. Logique pure, sans I/O, donc testable unitairement sans `tempfile`.

use std::cmp::Reverse;

use crate::entities::{CleanupCandidate, ScanCheckpoint, ScanStats};
use crate::events::ScanEvent;
use crate::value_objects::RiskLevel;

pub struct ScanAggregator {
    stats: ScanStats,
    retained: Vec<CleanupCandidate>,
    omitted: u64,
    top_n: usize,
    checkpoints: Vec<ScanCheckpoint>,
}

impl ScanAggregator {
    pub fn new(top_n: usize) -> Self {
        Self {
            stats: ScanStats::default(),
            retained: Vec::new(),
            omitted: 0,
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

    /// Compactage différé : la liste grossit jusqu'à deux fois le plafond, puis y est ramenée en temps
    /// linéaire. Coût amorti constant par candidat, là où une insertion triée déplacerait toute la liste.
    fn insert_candidate(&mut self, candidate: CleanupCandidate) {
        self.retained.push(candidate);
        if self.retained.len() >= self.top_n.saturating_mul(2) {
            self.compact();
        }
    }

    /// Les candidats actionnables passent avant les agrégats bruts `HighRisk` : sans cette priorité, les
    /// gros dossiers non reconnus évinceraient les petits artefacts réellement nettoyables.
    fn compact(&mut self) {
        if self.retained.len() <= self.top_n {
            return;
        }
        self.retained
            .select_nth_unstable_by_key(self.top_n, |candidate| {
                (
                    candidate.risk == RiskLevel::HighRisk,
                    Reverse(candidate.size),
                )
            });
        self.omitted += (self.retained.len() - self.top_n) as u64;
        self.retained.truncate(self.top_n);
    }

    /// Nombre de candidats observés mais écartés par le plafond.
    pub fn omitted_candidates(&self) -> u64 {
        self.omitted + self.retained.len().saturating_sub(self.top_n) as u64
    }

    /// Candidats conservés, du plus gros au plus petit.
    pub fn into_top_candidates(mut self) -> Vec<CleanupCandidate> {
        self.compact();
        self.retained
            .sort_by_key(|candidate| Reverse(candidate.size));
        self.retained
    }

    pub fn stats(&self) -> &ScanStats {
        &self.stats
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

        assert_eq!(aggregator.omitted_candidates(), 1);
        assert_eq!(sizes(aggregator), vec![100, 50]);
    }

    fn sizes(aggregator: ScanAggregator) -> Vec<u64> {
        aggregator
            .into_top_candidates()
            .iter()
            .map(|candidate| candidate.size.0)
            .collect()
    }

    #[test]
    fn every_dropped_candidate_is_counted_across_compactions() {
        let mut aggregator = ScanAggregator::new(3);
        for size in 1..=50 {
            aggregator.apply(&ScanEvent::CandidateFound(candidate(size)));
        }
        assert_eq!(aggregator.omitted_candidates(), 47);
        assert_eq!(sizes(aggregator), vec![50, 49, 48]);
    }

    #[test]
    fn a_small_safe_candidate_outlives_larger_raw_aggregates() {
        let mut aggregator = ScanAggregator::new(2);
        let mut safe = candidate(1);
        safe.risk = RiskLevel::Safe;
        aggregator.apply(&ScanEvent::CandidateFound(safe));
        for size in [10, 100, 50] {
            aggregator.apply(&ScanEvent::CandidateFound(candidate(size)));
        }
        assert_eq!(sizes(aggregator), vec![100, 1]);
    }
}
