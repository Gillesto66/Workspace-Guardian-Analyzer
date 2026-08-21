use crate::entities::{CleanupCategory, EntryInfo};
use crate::rules::HeuristicThresholds;
use crate::value_objects::{Confidence, RiskLevel};

use super::{matches_any_extension, HeuristicDetector, HeuristicMatch};

/// Signature ISO 9660 (docs/05-moteur-regles.md §7).
pub const SIGNATURE: &[u8] = b"CD001";
pub const SIGNATURE_OFFSET: usize = 0x8001;

pub struct IsoImageDetector;

impl HeuristicDetector for IsoImageDetector {
    fn id(&self) -> &'static str {
        "iso_image"
    }

    fn detect(
        &self,
        entry: &EntryInfo,
        sample: Option<&[u8]>,
        thresholds: &HeuristicThresholds,
    ) -> Option<HeuristicMatch> {
        if thresholds.enable_magic_bytes_sniffing {
            if let Some(sample) = sample {
                let end = SIGNATURE_OFFSET + SIGNATURE.len();
                if sample.len() >= end && &sample[SIGNATURE_OFFSET..end] == SIGNATURE {
                    return Some(HeuristicMatch {
                        matched_signal: "magic-bytes:CD001".to_string(),
                        category: CleanupCategory::IsoImage,
                        risk: RiskLevel::ReviewRecommended,
                        confidence: Confidence::new(0.95),
                        description: "Image disque ISO détectée par signature".to_string(),
                    });
                }
            }
        }

        let extension = matches_any_extension(&entry.name, &thresholds.iso_extensions)?;
        Some(HeuristicMatch {
            matched_signal: format!("extension:.{extension}"),
            category: CleanupCategory::IsoImage,
            risk: RiskLevel::ReviewRecommended,
            confidence: Confidence::new(0.6),
            description: "Image disque ISO détectée par extension (non confirmée par signature)"
                .to_string(),
        })
    }
}
