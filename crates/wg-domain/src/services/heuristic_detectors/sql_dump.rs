use crate::entities::{CleanupCategory, EntryInfo};
use crate::rules::HeuristicThresholds;
use crate::value_objects::{Confidence, RiskLevel};

use super::{matches_any_extension, HeuristicDetector, HeuristicMatch};

const CONTENT_SIGNATURES: &[&str] = &["CREATE TABLE", "INSERT INTO"];

pub struct SqlDumpDetector;

impl HeuristicDetector for SqlDumpDetector {
    fn id(&self) -> &'static str {
        "sql_dump"
    }

    fn detect(
        &self,
        entry: &EntryInfo,
        sample: Option<&[u8]>,
        thresholds: &HeuristicThresholds,
    ) -> Option<HeuristicMatch> {
        matches_any_extension(&entry.name, &thresholds.sql_dump_extensions)?;
        let sample = sample?;
        let content = String::from_utf8_lossy(sample).to_ascii_uppercase();
        let matched = CONTENT_SIGNATURES
            .iter()
            .find(|signature| content.contains(*signature))?;

        Some(HeuristicMatch {
            matched_signal: format!("content:{matched}"),
            category: CleanupCategory::SqlDump,
            risk: RiskLevel::HighRisk,
            confidence: Confidence::new(0.9),
            description:
                "Dump SQL détecté par extension et contenu — jamais supprimé automatiquement"
                    .to_string(),
        })
    }
}
