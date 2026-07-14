//! Composition root de l'application desktop (docs/02-architecture.md §2) : même rôle que
//! `crates/wg-cli/src/composition.rs`, adapté pour construire les deux variantes (réelle/dry-run) de
//! chaque Use Case sensible à l'écriture disque, nécessaires puisque le choix dry-run est ici une option
//! par requête (case à cocher côté UI) plutôt qu'un drapeau fixé au lancement du process comme en CLI.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::Mutex;

use wg_application::use_cases::{
    ExecuteCleanupUseCase, GenerateReportUseCase, LoadHistoryUseCase, ManageExclusionsUseCase,
    ManageFavoritesUseCase, ResumeScanUseCase, ScanWorkspaceUseCase,
};
use wg_domain::ports::{
    FileSystemPort, HistoryRepositoryPort, ReportGeneratorPort, RulesRepositoryPort,
    ScanCheckpointRepositoryPort, TrashPort,
};
use wg_infra_checkpoint::JsonCheckpointRepository;
use wg_infra_fs::{DryRunFileSystemDecorator, RealFileSystem};
use wg_infra_history::JsonlHistoryRepository;
use wg_infra_report::ReportGenerator;
use wg_infra_rules::YamlRulesRepository;
use wg_infra_trash::SystemTrash;

use crate::state::AppState;

pub fn build_state() -> AppState {
    let real_file_system: Arc<dyn FileSystemPort> = Arc::new(RealFileSystem::new());
    let dry_run_decorator = Arc::new(DryRunFileSystemDecorator::new(real_file_system.clone()));
    let dry_run_file_system: Arc<dyn FileSystemPort> = dry_run_decorator.clone();
    let dry_run_trash: Arc<dyn TrashPort> = dry_run_decorator;
    let real_trash: Arc<dyn TrashPort> = Arc::new(SystemTrash::new());

    let rules_repository: Arc<dyn RulesRepositoryPort> =
        Arc::new(YamlRulesRepository::new(user_rules_dir()));

    let report_generator: Arc<dyn ReportGeneratorPort> = Arc::new(ReportGenerator::new());

    let history: Arc<dyn HistoryRepositoryPort> =
        Arc::new(JsonlHistoryRepository::new(history_file_path()));

    let config_dir = wg_infra_config::JsonConfigRepository::default_config_path()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-config.json"));
    let config: Arc<dyn wg_domain::ports::ConfigRepositoryPort> =
        Arc::new(wg_infra_config::JsonConfigRepository::new(config_dir));

    // Partagé entre les deux variantes réelle/dry-run à dessein : le dry-run ne simule que les écritures
    // (`TrashPort`), jamais les lectures (`DryRunFileSystemDecorator` délègue intégralement le scan à
    // `RealFileSystem`) — un point de reprise capturé par l'une reste donc valide pour reprendre depuis
    // l'autre sur la même racine.
    let checkpoint_repository: Arc<dyn ScanCheckpointRepositoryPort> =
        Arc::new(JsonCheckpointRepository::new(checkpoints_dir()));

    let scan_workspace = Arc::new(
        ScanWorkspaceUseCase::new(real_file_system.clone(), rules_repository.clone())
            .with_checkpoint_repository(checkpoint_repository.clone()),
    );
    let scan_workspace_dry_run = Arc::new(
        ScanWorkspaceUseCase::new(dry_run_file_system.clone(), rules_repository)
            .with_checkpoint_repository(checkpoint_repository),
    );

    AppState {
        resume_scan: Arc::new(ResumeScanUseCase::new(scan_workspace.clone())),
        resume_scan_dry_run: Arc::new(ResumeScanUseCase::new(scan_workspace_dry_run.clone())),
        scan_workspace,
        scan_workspace_dry_run,
        execute_cleanup: Arc::new(ExecuteCleanupUseCase::new(
            real_file_system,
            real_trash,
            history.clone(),
            false,
        )),
        execute_cleanup_dry_run: Arc::new(ExecuteCleanupUseCase::new(
            dry_run_file_system,
            dry_run_trash,
            history.clone(),
            true,
        )),
        generate_report: Arc::new(GenerateReportUseCase::new(report_generator)),
        manage_exclusions: Arc::new(ManageExclusionsUseCase::new(config.clone())),
        manage_favorites: Arc::new(ManageFavoritesUseCase::new(config)),
        load_history: Arc::new(LoadHistoryUseCase::new(history)),
        active_scans: Mutex::new(HashMap::new()),
    }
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
