//! Services de domaine purs (logique métier testable sans aucune I/O) : agrégation (Phase 1), moteur de
//! règles contextuelles (Phase 2), détecteurs heuristiques (Phase 3).

mod aggregation;
pub mod heuristic_detectors;
pub mod rules_engine;
mod workspace_dashboard;

pub use aggregation::ScanAggregator;
pub use heuristic_detectors::{
    default_registry, required_sample_size, HeuristicDetector, HeuristicMatch,
};
pub use rules_engine::{match_directory, EcosystemMatch, HARD_DENYLIST};
pub use workspace_dashboard::{summarize_workspaces, TrendPoint, WorkspaceSummary};
