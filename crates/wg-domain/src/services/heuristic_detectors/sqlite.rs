use crate::entities::{CleanupCategory, EntryInfo};
use crate::rules::HeuristicThresholds;
use crate::value_objects::{Confidence, RiskLevel};

use super::{HeuristicDetector, HeuristicMatch};

/// Signature de fichier SQLite (docs/05-moteur-regles.md §7).
pub const SIGNATURE: &[u8] = b"SQLite format 3\0";

/// Tenté sur **tout** fichier, quelle que soit son extension — c'est justement le cas d'usage visé
/// (un `.log` qui est en réalité une base SQLite, docs/06-roadmap.md Phase 3).
pub struct SqliteDetector;

impl HeuristicDetector for SqliteDetector {
    fn id(&self) -> &'static str {
        "sqlite"
    }

    fn detect(
        &self,
        _entry: &EntryInfo,
        sample: Option<&[u8]>,
        thresholds: &HeuristicThresholds,
    ) -> Option<HeuristicMatch> {
        if !thresholds.enable_magic_bytes_sniffing {
            return None;
        }
        let sample = sample?;
        if sample.len() < SIGNATURE.len() || &sample[..SIGNATURE.len()] != SIGNATURE {
            return None;
        }

        Some(HeuristicMatch {
            matched_signal: "magic-bytes:SQLite format 3".to_string(),
            category: CleanupCategory::DatabaseFile,
            risk: RiskLevel::HighRisk,
            confidence: Confidence::new(0.95),
            description: "Base de données SQLite détectée par signature — jamais supprimée \
                          automatiquement, contenu potentiellement unique"
                .to_string(),
        })
    }
}
