//! Commandes Tauri de la boîte à outils PC (docs/adr/0017). Adaptateurs fins autour de
//! `ToolkitUseCases` : aucune logique ici, seulement la conversion d'erreur en chaîne pour l'IPC.
//! Chaque écriture identifie sa cible par un identifiant de catalogue, jamais par un chemin ou une
//! commande transmis par le frontend.

use std::path::PathBuf;

use tauri::State;
use wg_domain::toolkit::actions::{
    ActionPack, InstalledAppInfo, MaintenanceDescriptor, MaintenanceOutcome, ServiceInfo,
    ServiceStartMode, StartupEntry, TweakChange, TweakRequest, TweakState,
};
use wg_domain::toolkit::directory_size::DirectorySizeReport;
use wg_domain::toolkit::health::HealthReport;
use wg_domain::toolkit::journal::ToolkitJournalEntry;
use wg_domain::toolkit::space::{SpaceReclaimOutcome, SpaceTarget};

use crate::state::AppState;

fn to_ipc<T>(result: anyhow::Result<T>) -> Result<T, String> {
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn toolkit_check_health(state: State<'_, AppState>) -> Result<HealthReport, String> {
    to_ipc(state.toolkit.check_health.execute().await)
}

/// Présentation animée autonome du bilan, écrite ensuite par `write_text_file` vers un chemin choisi
/// dans la boîte de dialogue native — même générateur que `wg health --presentation`.
#[tauri::command]
pub fn toolkit_health_presentation(report: HealthReport) -> Result<String, String> {
    wg_infra_report::health_presentation::generate(&report).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn toolkit_preview_space(
    state: State<'_, AppState>,
    include_developer_caches: bool,
) -> Result<Vec<SpaceTarget>, String> {
    to_ipc(
        state
            .toolkit
            .free_space
            .preview(include_developer_caches)
            .await,
    )
}

#[tauri::command]
pub async fn toolkit_free_space(
    state: State<'_, AppState>,
    target_ids: Vec<String>,
    include_developer_caches: bool,
) -> Result<Vec<SpaceReclaimOutcome>, String> {
    to_ipc(
        state
            .toolkit
            .free_space
            .execute(&target_ids, include_developer_caches)
            .await,
    )
}

#[tauri::command]
pub async fn toolkit_list_tweaks(
    state: State<'_, AppState>,
    pack: Option<ActionPack>,
) -> Result<Vec<TweakState>, String> {
    to_ipc(state.toolkit.tweaks.list(pack).await)
}

#[tauri::command]
pub async fn toolkit_apply_tweaks(
    state: State<'_, AppState>,
    requests: Vec<TweakRequest>,
) -> Result<Vec<TweakChange>, String> {
    to_ipc(state.toolkit.tweaks.apply(&requests).await)
}

#[tauri::command]
pub async fn toolkit_apply_recommended(
    state: State<'_, AppState>,
    pack: ActionPack,
) -> Result<Vec<TweakChange>, String> {
    to_ipc(state.toolkit.tweaks.apply_recommended(pack).await)
}

#[tauri::command]
pub async fn toolkit_restore_tweak(state: State<'_, AppState>, id: String) -> Result<(), String> {
    to_ipc(state.toolkit.tweaks.restore(&id).await)
}

#[tauri::command]
pub fn toolkit_list_maintenance(
    state: State<'_, AppState>,
    pack: Option<ActionPack>,
) -> Vec<MaintenanceDescriptor> {
    state.toolkit.maintenance.catalog(pack)
}

#[tauri::command]
pub async fn toolkit_run_maintenance(
    state: State<'_, AppState>,
    id: String,
) -> Result<MaintenanceOutcome, String> {
    to_ipc(state.toolkit.maintenance.run(&id).await)
}

#[tauri::command]
pub async fn toolkit_list_startup(state: State<'_, AppState>) -> Result<Vec<StartupEntry>, String> {
    to_ipc(state.toolkit.startup.list().await)
}

#[tauri::command]
pub async fn toolkit_set_startup(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    to_ipc(state.toolkit.startup.set_enabled(&id, enabled).await)
}

#[tauri::command]
pub async fn toolkit_list_apps(
    state: State<'_, AppState>,
) -> Result<Vec<InstalledAppInfo>, String> {
    to_ipc(state.toolkit.apps.list().await)
}

#[tauri::command]
pub async fn toolkit_uninstall_app(state: State<'_, AppState>, id: String) -> Result<(), String> {
    to_ipc(state.toolkit.apps.uninstall(&id).await)
}

#[tauri::command]
pub async fn toolkit_list_services(
    state: State<'_, AppState>,
    optional_only: bool,
) -> Result<Vec<ServiceInfo>, String> {
    to_ipc(state.toolkit.services.list(optional_only).await)
}

#[tauri::command]
pub async fn toolkit_set_service(
    state: State<'_, AppState>,
    name: String,
    mode: ServiceStartMode,
) -> Result<(), String> {
    to_ipc(state.toolkit.services.set_start_mode(&name, mode).await)
}

#[tauri::command]
pub async fn toolkit_measure_directory(
    state: State<'_, AppState>,
    path: PathBuf,
    top: usize,
) -> Result<DirectorySizeReport, String> {
    to_ipc(state.toolkit.measure_directory.execute(&path, top).await)
}

#[tauri::command]
pub fn toolkit_journal(state: State<'_, AppState>) -> Result<Vec<ToolkitJournalEntry>, String> {
    to_ipc(state.toolkit.journal())
}
