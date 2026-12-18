//! Services de domaine purs (logique métier testable sans aucune I/O) : agrégation (Phase 1), moteur de
//! règles contextuelles (Phase 2), détecteurs heuristiques (Phase 3).

mod aggregation;
pub mod custom_rules;
pub mod heuristic_detectors;
pub mod rules_engine;
pub mod system_residues;
mod tracked_files;
mod workspace_dashboard;

pub use aggregation::ScanAggregator;
pub use custom_rules::{is_system_critical_path, matches as matches_custom_rule};
pub use heuristic_detectors::{
    default_registry, required_sample_size, HeuristicDetector, HeuristicMatch,
};
pub use rules_engine::{match_directory, EcosystemMatch, EcosystemMatcher, HARD_DENYLIST};
pub use system_residues::cross_reference as cross_reference_system_residues;
pub use tracked_files::{apply_tracking_status, deletion_refusal};
pub use workspace_dashboard::{summarize_workspaces, TrendPoint, WorkspaceSummary};
