use crate::entities::{CleanupCategory, EntryInfo};
use crate::rules::HeuristicThresholds;
use crate::value_objects::{Confidence, RiskLevel};

use super::{matches_any_extension, HeuristicDetector, HeuristicMatch};

pub struct ArchiveDetector;

impl HeuristicDetector for ArchiveDetector {
    fn id(&self) -> &'static str {
        "archive"
    }

    fn detect(
        &self,
        entry: &EntryInfo,
        _sample: Option<&[u8]>,
        thresholds: &HeuristicThresholds,
    ) -> Option<HeuristicMatch> {
        let extension = matches_any_extension(&entry.name, &thresholds.archive_extensions)?;
        Some(HeuristicMatch {
            matched_signal: format!("extension:.{extension}"),
            category: CleanupCategory::Archive,
            risk: RiskLevel::ReviewRecommended,
            confidence: Confidence::new(0.6),
            description: "Archive détectée par extension — vérifier avant suppression".to_string(),
        })
    }
}
