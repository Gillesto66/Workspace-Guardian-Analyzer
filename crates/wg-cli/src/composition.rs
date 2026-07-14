//! Composition root du binaire CLI (docs/02-architecture.md §2). Assemble les adaptateurs concrets
//! derrière `Arc<dyn Trait>` injectés dans les Use Cases de `wg-application` — le choix dry-run est un
//! câblage ici, jamais une branche conditionnelle dans le Use Case lui-même (ADR 0005).

use std::path::PathBuf;
use std::sync::Arc;

use wg_application::use_cases::{
    ExecuteCleanupUseCase, GenerateReportUseCase, ResumeScanUseCase, ScanWorkspaceUseCase,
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

/// `wg-cli` n'expose que scan/report/clean (docs/03-arborescence.md) : la gestion des favoris/exclusions/
/// historique (`ManageFavoritesUseCase`, `ManageExclusionsUseCase`, `LoadHistoryUseCase`) n'a de commande
/// dédiée que côté application Tauri (`history_commands.rs`, `settings_commands.rs`) — leur composition
/// root respective construit ces Use Cases, pas celle-ci.
pub struct AppContainer {
    pub scan_workspace: Arc<ScanWorkspaceUseCase>,
    pub resume_scan: Arc<ResumeScanUseCase>,
    pub generate_report: Arc<GenerateReportUseCase>,
    pub execute_cleanup: Arc<ExecuteCleanupUseCase>,
}

pub fn build_container(dry_run: bool) -> AppContainer {
    let real_file_system: Arc<dyn FileSystemPort> = Arc::new(RealFileSystem::new());

    // En dry-run, le même décorateur sert à la fois de `FileSystemPort` (lectures passthrough) et de
    // `TrashPort` (écritures simulées, jamais exécutées) — câblage, jamais une branche `if dry_run` dans
    // les Use Cases eux-mêmes (ADR 0005).
    let (file_system, trash): (Arc<dyn FileSystemPort>, Arc<dyn TrashPort>) = if dry_run {
        let decorator = Arc::new(DryRunFileSystemDecorator::new(real_file_system));
        (decorator.clone(), decorator)
    } else {
        (real_file_system, Arc::new(SystemTrash::new()))
    };

    let rules_repository: Arc<dyn RulesRepositoryPort> =
        Arc::new(YamlRulesRepository::new(user_rules_dir()));

    let report_generator: Arc<dyn ReportGeneratorPort> = Arc::new(ReportGenerator::new());

    let history: Arc<dyn HistoryRepositoryPort> =
        Arc::new(JsonlHistoryRepository::new(history_file_path()));

    let checkpoint_repository: Arc<dyn ScanCheckpointRepositoryPort> =
        Arc::new(JsonCheckpointRepository::new(checkpoints_dir()));

    let scan_workspace = Arc::new(
        ScanWorkspaceUseCase::new(file_system.clone(), rules_repository)
            .with_checkpoint_repository(checkpoint_repository),
    );

    AppContainer {
        resume_scan: Arc::new(ResumeScanUseCase::new(scan_workspace.clone())),
        scan_workspace,
        generate_report: Arc::new(GenerateReportUseCase::new(report_generator)),
        execute_cleanup: Arc::new(ExecuteCleanupUseCase::new(
            file_system,
            trash,
            history,
            dry_run,
        )),
    }
}

/// Répertoire de règles utilisateur (docs/05-moteur-regles.md §6) : `~/.config/workspace-guardian/rules/`
/// sur Linux, `%APPDATA%/workspace-guardian/rules/` sur Windows, `~/Library/Application Support/...` sur
/// macOS. `None` si le répertoire de configuration ne peut pas être résolu — `YamlRulesRepository` retombe
/// alors silencieusement sur les règles bundled uniquement.
fn user_rules_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
        .map(|dirs| dirs.config_dir().join("rules"))
}

/// Fichier JSONL d'historique (docs/06-roadmap.md Phase 4/6) : `~/.local/share/workspace-guardian/`
/// (Linux), `%APPDATA%/workspace-guardian/data/` (Windows), `~/Library/Application Support/...` (macOS).
/// Repli sur un chemin relatif si le répertoire de données ne peut pas être résolu — jamais un panic.
fn history_file_path() -> PathBuf {
    directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
        .map(|dirs| dirs.data_dir().join("history.jsonl"))
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-history.jsonl"))
}

/// Répertoire des points de reprise (Phase 7) — voir `JsonCheckpointRepository::default_checkpoints_dir`.
/// Repli sur un chemin relatif si le répertoire de données ne peut pas être résolu, même convention que
/// `history_file_path` ci-dessus.
fn checkpoints_dir() -> PathBuf {
    JsonCheckpointRepository::default_checkpoints_dir()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-checkpoints"))
}
