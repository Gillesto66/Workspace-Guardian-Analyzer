use std::time::SystemTime;

use crate::entities::{CleanupCategory, EntryInfo};
use crate::rules::HeuristicThresholds;
use crate::value_objects::{Confidence, RiskLevel};

use super::{matches_any_extension, HeuristicDetector, HeuristicMatch};

const SECONDS_PER_DAY: u64 = 86_400;

pub struct OldLogDetector;

impl HeuristicDetector for OldLogDetector {
    fn id(&self) -> &'static str {
        "old_log"
    }

    fn detect(
        &self,
        entry: &EntryInfo,
        _sample: Option<&[u8]>,
        thresholds: &HeuristicThresholds,
    ) -> Option<HeuristicMatch> {
        let extension = matches_any_extension(&entry.name, &thresholds.old_log_extensions)?;

        let age_days = SystemTime::now()
            .duration_since(entry.modified)
            .ok()?
            .as_secs()
            / SECONDS_PER_DAY;
        if age_days < thresholds.old_log_min_age_days as u64 {
            return None;
        }

        Some(HeuristicMatch {
            matched_signal: format!("extension:.{extension},age_days:{age_days}"),
            category: CleanupCategory::Logs,
            risk: RiskLevel::Safe,
            confidence: Confidence::new(0.7),
            description: format!(
                "Fichier de log de plus de {} jours, régénérable",
                thresholds.old_log_min_age_days
            ),
        })
    }
}
