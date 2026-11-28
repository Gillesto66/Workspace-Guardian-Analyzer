//! État géré par Tauri (`tauri::State`, docs/03-arborescence.md) : les Use Cases assemblés par
//! `composition.rs`, plus le registre des annulations de scans en cours (une par `scan_handle`, un
//! identifiant de corrélation propre à cette couche — distinct du `ScanSessionId` du domaine, connu
//! seulement après le premier événement de scan).

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::Mutex;

use wg_application::use_cases::toolkit::ToolkitUseCases;
use wg_application::use_cases::{
    EvaluateCustomRuleUseCase, ExecuteCleanupUseCase, GenerateReportUseCase, LoadHistoryUseCase,
    ManageCustomRulesUseCase, ManageDeletionBehaviorUseCase, ManageExclusionsUseCase,
    ManageFavoritesUseCase, ManagePluginsUseCase, ManageReportBrandingUseCase,
    ManageScanProfilesUseCase, ResumeScanUseCase, ScanSystemResiduesUseCase, ScanWorkspaceUseCase,
    WorkspaceDashboardUseCase,
};
use wg_domain::ports::TrashPort;
use wg_domain::CancellationToken;

/// Deux variantes de chaque Use Case sensible à l'écriture disque (réelle / dry-run), câblées une fois au
/// démarrage (ADR 0005) — la commande choisit laquelle appeler selon la requête, jamais une branche `if
/// dry_run` à l'intérieur d'un Use Case.
pub struct AppState {
    pub scan_workspace: Arc<ScanWorkspaceUseCase>,
    pub scan_workspace_dry_run: Arc<ScanWorkspaceUseCase>,
    pub resume_scan: Arc<ResumeScanUseCase>,
    pub resume_scan_dry_run: Arc<ResumeScanUseCase>,
    pub execute_cleanup: Arc<ExecuteCleanupUseCase>,
    pub execute_cleanup_dry_run: Arc<ExecuteCleanupUseCase>,
    pub generate_report: Arc<GenerateReportUseCase>,
    pub manage_exclusions: Arc<ManageExclusionsUseCase>,
    pub manage_favorites: Arc<ManageFavoritesUseCase>,
    pub manage_plugins: Arc<ManagePluginsUseCase>,
    pub manage_scan_profiles: Arc<ManageScanProfilesUseCase>,
    pub manage_report_branding: Arc<ManageReportBrandingUseCase>,
    pub manage_deletion_behavior: Arc<ManageDeletionBehaviorUseCase>,
    pub scan_system_residues: Arc<ScanSystemResiduesUseCase>,
    pub manage_custom_rules: Arc<ManageCustomRulesUseCase>,
    pub evaluate_custom_rule: Arc<EvaluateCustomRuleUseCase>,
    pub load_history: Arc<LoadHistoryUseCase>,
    /// Corbeille réelle uniquement (Phase 14, docs/adr/0012) : localiser un élément n'a de sens que pour
    /// une suppression qui a réellement eu lieu — jamais la variante dry-run, qui ne déplace rien pour de
    /// vrai.
    pub trash: Arc<dyn TrashPort>,
    pub workspace_dashboard: Arc<WorkspaceDashboardUseCase>,
    /// Boîte à outils PC (docs/adr/0017), journal partagé avec la CLI.
    pub toolkit: Arc<ToolkitUseCases>,
    pub active_scans: Mutex<HashMap<String, CancellationToken>>,
}
