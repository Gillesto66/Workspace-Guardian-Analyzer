//! Composition root du binaire CLI (docs/02-architecture.md §2). Assemble les adaptateurs concrets
//! derrière `Arc<dyn Trait>` injectés dans les Use Cases de `wg-application` — le choix dry-run est un
//! câblage ici, jamais une branche conditionnelle dans le Use Case lui-même (ADR 0005).

use std::path::PathBuf;
use std::sync::Arc;

use wg_application::use_cases::toolkit::ToolkitUseCases;
use wg_application::use_cases::{
    ExecuteCleanupUseCase, GenerateReportUseCase, ResumeScanUseCase, ScanWorkspaceUseCase,
    SyncProfileUseCase,
};
use wg_domain::ports::{
    ConfigRepositoryPort, FileSystemPort, HistoryRepositoryPort, PluginDetectorPort,
    ReportGeneratorPort, RulesRepositoryPort, ScanCheckpointRepositoryPort, TrashPort,
    VersionControlPort,
};
use wg_infra_checkpoint::JsonCheckpointRepository;
use wg_infra_config::JsonConfigRepository;
use wg_infra_fs::{DryRunFileSystemDecorator, GitTrackingInspector, RealFileSystem};
use wg_infra_history::{JsonlHistoryRepository, JsonlToolkitJournal};
use wg_infra_report::ReportGenerator;
use wg_infra_rules::YamlRulesRepository;
use wg_infra_trash::SystemTrash;
use wg_plugin_wasm::{NullPluginDetector, WasmPluginDetector};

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

/// `enabled_plugins` : ids de plugins WASM Tier 2 explicitement activés pour cette invocation
/// (`--enable-plugin`, docs/adr/0009) — `wg-cli` n'a pas de configuration persistée partagée avec l'app
/// desktop (voir le commentaire sur `AppContainer` ci-dessus), donc pas d'`AppConfig.enabled_plugins` à
/// lire ici : l'activation est explicite à chaque invocation, jamais un état caché entre deux exécutions.
pub fn build_container(dry_run: bool, enabled_plugins: Vec<String>) -> AppContainer {
    let plugin_detector: Arc<dyn PluginDetectorPort> =
        match WasmPluginDetector::load_from_dir(&plugins_dir(), enabled_plugins) {
            Ok(detector) => Arc::new(detector),
            Err(error) => {
                tracing::warn!(
                    %error,
                    "chargement des plugins WASM échoué, Tier 2 désactivé pour cette exécution"
                );
                Arc::new(NullPluginDetector)
            }
        };
    let real_file_system: Arc<dyn FileSystemPort> =
        Arc::new(RealFileSystem::new().with_plugin_detector(plugin_detector));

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

    let version_control: Arc<dyn VersionControlPort> = Arc::new(GitTrackingInspector);

    let scan_workspace = Arc::new(
        ScanWorkspaceUseCase::new(file_system.clone(), rules_repository)
            .with_checkpoint_repository(checkpoint_repository)
            .with_version_control(version_control.clone()),
    );

    AppContainer {
        resume_scan: Arc::new(ResumeScanUseCase::new(scan_workspace.clone())),
        scan_workspace,
        generate_report: Arc::new(GenerateReportUseCase::new(report_generator)),
        execute_cleanup: Arc::new(
            ExecuteCleanupUseCase::new(file_system, trash, history, dry_run)
                .with_version_control(version_control),
        ),
    }
}

/// Répertoire de plugins WASM utilisateur (docs/adr/0009) — même convention que `user_rules_dir`.
fn plugins_dir() -> PathBuf {
    directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
        .map(|dirs| dirs.config_dir().join("plugins"))
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-plugins"))
}

/// Répertoire de règles utilisateur (docs/05-moteur-regles.md §6) : `~/.config/workspace-guardian/rules/`
/// sur Linux, `%APPDATA%/workspace-guardian/rules/` sur Windows, `~/Library/Application Support/...` sur
/// macOS. `None` si le répertoire de configuration ne peut pas être résolu — `YamlRulesRepository` retombe
/// alors silencieusement sur les règles bundled uniquement. `pub(crate)` : réutilisé par
/// `commands::profile` (Phase 13) pour construire son propre `YamlRulesRepository`, sans passer par
/// `build_container` qui construirait aussi le reste (plugins, `RealFileSystem`, historique...), inutile
/// pour un simple export/import de profil.
pub(crate) fn user_rules_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("dev", "workspace-guardian", "workspace-guardian")
        .map(|dirs| dirs.config_dir().join("rules"))
}

/// Composition légère dédiée à l'export/import de profil (docs/09-roadmap-v2.md Phase 13) : seul
/// `ConfigRepositoryPort` est construit ici, jamais tout `AppContainer` (chargement de plugins WASM,
/// `RealFileSystem`, historique, checkpoints) — inutile et risqué pour les 3 commandes existantes de le
/// coupler à cette nouvelle capacité.
pub fn build_profile_sync(
    rules_repository: Arc<dyn RulesRepositoryPort>,
) -> Arc<SyncProfileUseCase> {
    let config_path = JsonConfigRepository::default_config_path()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-config.json"));
    let config: Arc<dyn ConfigRepositoryPort> = Arc::new(JsonConfigRepository::new(config_path));
    Arc::new(SyncProfileUseCase::new(config, rules_repository))
}

/// Boîte à outils PC (docs/adr/0017) : adaptateurs natifs + journal partagé avec l'application desktop
/// (même fichier `toolkit-journal.jsonl`), pour qu'un réglage appliqué en CLI puisse être restauré depuis
/// l'interface et inversement.
pub fn build_toolkit() -> ToolkitUseCases {
    let journal_path = JsonlToolkitJournal::default_path()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-toolkit-journal.jsonl"));
    ToolkitUseCases::new(wg_infra_toolkit::native_ports(Arc::new(
        JsonlToolkitJournal::new(journal_path),
    )))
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
