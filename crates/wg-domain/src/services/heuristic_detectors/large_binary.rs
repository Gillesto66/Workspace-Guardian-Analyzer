use crate::entities::{CleanupCategory, EntryInfo};
use crate::rules::HeuristicThresholds;
use crate::value_objects::{Confidence, RiskLevel};

use super::{HeuristicDetector, HeuristicMatch};

pub struct LargeBinaryDetector;

impl HeuristicDetector for LargeBinaryDetector {
    fn id(&self) -> &'static str {
        "large_binary"
    }

    fn detect(
        &self,
        entry: &EntryInfo,
        _sample: Option<&[u8]>,
        thresholds: &HeuristicThresholds,
    ) -> Option<HeuristicMatch> {
        if entry.size < thresholds.large_binary_min_size {
            return None;
        }

        Some(HeuristicMatch {
            matched_signal: format!("size:{}", entry.size.human_readable()),
            category: CleanupCategory::LargeBinary,
            risk: RiskLevel::HighRisk,
            confidence: Confidence::new(0.5),
            description: "Fichier volumineux inhabituel, à vérifier manuellement".to_string(),
        })
    }
}
