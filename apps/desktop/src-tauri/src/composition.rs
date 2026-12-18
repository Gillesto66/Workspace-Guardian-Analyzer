//! Composition root de l'application desktop (docs/02-architecture.md §2) : même rôle que
//! `crates/wg-cli/src/composition.rs`, adapté pour construire les deux variantes (réelle/dry-run) de
//! chaque Use Case sensible à l'écriture disque, nécessaires puisque le choix dry-run est ici une option
//! par requête (case à cocher côté UI) plutôt qu'un drapeau fixé au lancement du process comme en CLI.

use std::collections::HashMap;
use std::path::PathBuf;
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
use wg_domain::ports::{
    ConfigRepositoryPort, FileSystemPort, HistoryRepositoryPort, PluginDetectorPort,
    ReportGeneratorPort, RulesRepositoryPort, ScanCheckpointRepositoryPort, TrashPort,
    VersionControlPort,
};
use wg_infra_checkpoint::JsonCheckpointRepository;
use wg_infra_fs::{DryRunFileSystemDecorator, GitTrackingInspector, RealFileSystem};
use wg_infra_history::{JsonlHistoryRepository, JsonlToolkitJournal};
use wg_infra_report::ReportGenerator;
use wg_infra_rules::YamlRulesRepository;
use wg_infra_system_residues::SystemResidueDetector;
use wg_infra_trash::SystemTrash;
use wg_plugin_wasm::{NullPluginDetector, WasmPluginDetector};

use crate::state::AppState;

pub fn build_state() -> AppState {
    let config_dir = wg_infra_config::JsonConfigRepository::default_config_path()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-config.json"));
    let config: Arc<dyn ConfigRepositoryPort> =
        Arc::new(wg_infra_config::JsonConfigRepository::new(config_dir));

    // Tier 2 (docs/adr/0009) : chargé une fois au démarrage, à partir de l'ensemble de plugins activés
    // persisté. Une bascule ultérieure depuis les Réglages (`ManagePluginsUseCase`) met à jour ce même
    // détecteur partagé en mémoire (`set_enabled`), sans jamais reconstruire `RealFileSystem`.
    let enabled_plugins = config
        .load()
        .map(|app_config| app_config.enabled_plugins)
        .unwrap_or_default();
    let plugin_detector: Arc<dyn PluginDetectorPort> = build_plugin_detector(enabled_plugins);

    let real_file_system: Arc<dyn FileSystemPort> =
        Arc::new(RealFileSystem::new().with_plugin_detector(plugin_detector.clone()));
    let dry_run_decorator = Arc::new(DryRunFileSystemDecorator::new(real_file_system.clone()));
    let dry_run_file_system: Arc<dyn FileSystemPort> = dry_run_decorator.clone();
    let dry_run_trash: Arc<dyn TrashPort> = dry_run_decorator;
    let real_trash: Arc<dyn TrashPort> = Arc::new(SystemTrash::new());

    let rules_repository: Arc<dyn RulesRepositoryPort> =
        Arc::new(YamlRulesRepository::new(user_rules_dir()));

    let report_generator: Arc<dyn ReportGeneratorPort> = Arc::new(ReportGenerator::new());

    let history: Arc<dyn HistoryRepositoryPort> =
        Arc::new(JsonlHistoryRepository::new(history_file_path()));

    // Partagé entre les deux variantes réelle/dry-run à dessein : le dry-run ne simule que les écritures
    // (`TrashPort`), jamais les lectures (`DryRunFileSystemDecorator` délègue intégralement le scan à
    // `RealFileSystem`) — un point de reprise capturé par l'une reste donc valide pour reprendre depuis
    // l'autre sur la même racine.
    let checkpoint_repository: Arc<dyn ScanCheckpointRepositoryPort> =
        Arc::new(JsonCheckpointRepository::new(checkpoints_dir()));

    let version_control: Arc<dyn VersionControlPort> = Arc::new(GitTrackingInspector);

    let scan_workspace = Arc::new(
        ScanWorkspaceUseCase::new(real_file_system.clone(), rules_repository.clone())
            .with_checkpoint_repository(checkpoint_repository.clone())
            .with_version_control(version_control.clone()),
    );
    let scan_workspace_dry_run = Arc::new(
        ScanWorkspaceUseCase::new(dry_run_file_system.clone(), rules_repository)
            .with_checkpoint_repository(checkpoint_repository)
            .with_version_control(version_control.clone()),
    );

    AppState {
        resume_scan: Arc::new(ResumeScanUseCase::new(scan_workspace.clone())),
        resume_scan_dry_run: Arc::new(ResumeScanUseCase::new(scan_workspace_dry_run.clone())),
        scan_workspace,
        scan_workspace_dry_run,
        execute_cleanup: Arc::new(
            ExecuteCleanupUseCase::new(
                real_file_system.clone(),
                real_trash.clone(),
                history.clone(),
                false,
            )
            .with_version_control(version_control.clone()),
        ),
        execute_cleanup_dry_run: Arc::new(
            ExecuteCleanupUseCase::new(dry_run_file_system, dry_run_trash, history.clone(), true)
                .with_version_control(version_control.clone()),
        ),
        generate_report: Arc::new(GenerateReportUseCase::new(report_generator)),
        manage_exclusions: Arc::new(ManageExclusionsUseCase::new(config.clone())),
        manage_favorites: Arc::new(ManageFavoritesUseCase::new(config.clone())),
        manage_plugins: Arc::new(ManagePluginsUseCase::new(config.clone(), plugin_detector)),
        manage_scan_profiles: Arc::new(ManageScanProfilesUseCase::new(config.clone())),
        manage_report_branding: Arc::new(ManageReportBrandingUseCase::new(config.clone())),
        manage_deletion_behavior: Arc::new(ManageDeletionBehaviorUseCase::new(config.clone())),
        scan_system_residues: Arc::new(ScanSystemResiduesUseCase::new(Arc::new(
            SystemResidueDetector::new(),
        ))),
        manage_custom_rules: Arc::new(ManageCustomRulesUseCase::new(config.clone())),
        evaluate_custom_rule: Arc::new(
            EvaluateCustomRuleUseCase::new(real_file_system.clone(), config.clone())
                .with_version_control(version_control),
        ),
        workspace_dashboard: Arc::new(WorkspaceDashboardUseCase::new(config, history.clone())),
        load_history: Arc::new(LoadHistoryUseCase::new(history)),
        trash: real_trash,
        toolkit: Arc::new(build_toolkit()),
        active_scans: Mutex::new(HashMap::new()),
    }
}

/// Même câblage et même fichier de journal que `wg-cli` (`composition::build_toolkit`).
fn build_toolkit() -> ToolkitUseCases {
    let journal_path = JsonlToolkitJournal::default_path()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-toolkit-journal.jsonl"));
    ToolkitUseCases::new(wg_infra_toolkit::native_ports(Arc::new(
        JsonlToolkitJournal::new(journal_path),
    )))
}

/// Charge les plugins WASM Tier 2 depuis le répertoire utilisateur (docs/adr/0009). Une erreur de
/// chargement (répertoire illisible, moteur wasmtime indisponible) ne doit jamais empêcher le démarrage de
/// l'application : dégradation vers `NullPluginDetector` (aucun plugin), journalisée, exactement comme un
/// fichier de règles ou de configuration absent/invalide ailleurs dans cette composition root.
fn build_plugin_detector(enabled_plugins: Vec<String>) -> Arc<dyn PluginDetectorPort> {
    match WasmPluginDetector::load_from_dir(&plugins_dir(), enabled_plugins) {
        Ok(detector) => Arc::new(detector),
        Err(error) => {
            tracing::warn!(%error, "chargement des plugins WASM échoué, Tier 2 désactivé pour cette session");
            Arc::new(NullPluginDetector)
        }
    }
}

/// Répertoire de plugins WASM utilisateur (docs/adr/0009) — même convention que `user_rules_dir`.
fn plugins_dir() -> PathBuf {
    directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
        .map(|dirs| dirs.config_dir().join("plugins"))
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-plugins"))
}

/// Répertoire de règles utilisateur (docs/05-moteur-regles.md §6) — voir `wg-cli/src/composition.rs`.
fn user_rules_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
        .map(|dirs| dirs.config_dir().join("rules"))
}

/// Fichier JSONL d'historique — voir `wg-cli/src/composition.rs`.
fn history_file_path() -> PathBuf {
    directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
        .map(|dirs| dirs.data_dir().join("history.jsonl"))
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-history.jsonl"))
}

/// Répertoire des points de reprise (Phase 7) — voir `wg-cli/src/composition.rs`.
fn checkpoints_dir() -> PathBuf {
    JsonCheckpointRepository::default_checkpoints_dir()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-checkpoints"))
}
