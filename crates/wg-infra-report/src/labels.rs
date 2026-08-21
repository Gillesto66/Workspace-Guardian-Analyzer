//! Étiquettes textuelles stables pour les enums du domaine, partagées par les exports CSV et HTML —
//! un seul point de vérité pour la correspondance enum -> texte affiché/exporté.

use wg_domain::entities::{CandidateKind, CandidateOrigin, CleanupCategory};
use wg_domain::value_objects::RiskLevel;

pub(crate) fn kind_label(kind: CandidateKind) -> &'static str {
    match kind {
        CandidateKind::Directory => "directory",
        CandidateKind::File => "file",
    }
}

pub(crate) fn risk_label(risk: RiskLevel) -> &'static str {
    match risk {
        RiskLevel::Safe => "safe",
        RiskLevel::ReviewRecommended => "review-recommended",
        RiskLevel::Advanced => "advanced",
        RiskLevel::HighRisk => "high-risk",
    }
}

pub(crate) fn category_label(category: CleanupCategory) -> &'static str {
    match category {
        CleanupCategory::Dependencies => "dependencies",
        CleanupCategory::BuildCache => "build-cache",
        CleanupCategory::VirtualEnv => "virtual-env",
        CleanupCategory::Logs => "logs",
        CleanupCategory::Archive => "archive",
        CleanupCategory::VideoMedia => "video-media",
        CleanupCategory::DatabaseFile => "database-file",
        CleanupCategory::SqlDump => "sql-dump",
        CleanupCategory::IsoImage => "iso-image",
        CleanupCategory::LargeBinary => "large-binary",
        CleanupCategory::DuplicateFile => "duplicate-file",
        CleanupCategory::AppResidue => "app-residue",
        CleanupCategory::Other => "other",
    }
}

pub(crate) fn origin_label(origin: &CandidateOrigin) -> String {
    match origin {
        CandidateOrigin::EcosystemRule {
            ecosystem_id,
            rule_target_id,
            ..
        } => {
            format!("ecosystem_rule:{ecosystem_id}:{rule_target_id}")
        }
        CandidateOrigin::Heuristic { detector_id, .. } => format!("heuristic:{detector_id}"),
        CandidateOrigin::OrphanHeuristic {
            expected_ecosystem_id,
        } => {
            format!("orphan_heuristic:{expected_ecosystem_id}")
        }
        CandidateOrigin::RawSizeAggregate => "raw_size_aggregate".to_string(),
        CandidateOrigin::PluginRule {
            plugin_id,
            ecosystem_id,
            rule_target_id,
            ..
        } => {
            format!("plugin_rule:{plugin_id}:{ecosystem_id}:{rule_target_id}")
        }
        CandidateOrigin::DuplicateContent {
            content_hash,
            duplicate_of,
        } => {
            format!(
                "duplicate_content:{content_hash}:{}",
                duplicate_of.display()
            )
        }
        CandidateOrigin::SystemResidue {
            associated_app_name,
            ..
        } => format!(
            "system_residue:{}",
            associated_app_name.as_deref().unwrap_or("unknown")
        ),
        CandidateOrigin::CustomRule { rule_id, .. } => format!("custom_rule:{rule_id}"),
    }
}
