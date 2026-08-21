//! Commandes Tauri de favoris/exclusions (docs/02-architecture.md §6). Consommées par l'écran Results
//! (bascule favori/exclusion sur un candidat, docs/07-tests-acceptation.md §5) et par l'écran Settings
//! (liste des exclusions actives). `ManageFavoritesUseCase`/`ManageExclusionsUseCase` sont synchrones
//! (I/O fichier via `wg-infra-config`) : enveloppés dans `spawn_blocking` pour ne jamais bloquer le
//! runtime async de Tauri.

use std::path::PathBuf;

use tauri::State;
use wg_domain::entities::ScanProfile;
use wg_domain::ports::PluginDescriptor;
use wg_domain::value_objects::DeletionBehavior;

use crate::state::AppState;

fn paths_to_strings(paths: Vec<PathBuf>) -> Vec<String> {
    paths
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

#[tauri::command]
pub async fn list_favorites(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let use_case = state.manage_favorites.clone();
    tokio::task::spawn_blocking(move || use_case.list())
        .await
        .map_err(|error| error.to_string())?
        .map(paths_to_strings)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn add_favorite(state: State<'_, AppState>, path: String) -> Result<Vec<String>, String> {
    let use_case = state.manage_favorites.clone();
    tokio::task::spawn_blocking(move || use_case.add(PathBuf::from(path)))
        .await
        .map_err(|error| error.to_string())?
        .map(paths_to_strings)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn remove_favorite(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<String>, String> {
    let use_case = state.manage_favorites.clone();
    tokio::task::spawn_blocking(move || use_case.remove(&PathBuf::from(path)))
        .await
        .map_err(|error| error.to_string())?
        .map(paths_to_strings)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_exclusions(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let use_case = state.manage_exclusions.clone();
    tokio::task::spawn_blocking(move || use_case.list())
        .await
        .map_err(|error| error.to_string())?
        .map(paths_to_strings)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn add_exclusion(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<String>, String> {
    let use_case = state.manage_exclusions.clone();
    tokio::task::spawn_blocking(move || use_case.add(PathBuf::from(path)))
        .await
        .map_err(|error| error.to_string())?
        .map(paths_to_strings)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn remove_exclusion(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<String>, String> {
    let use_case = state.manage_exclusions.clone();
    tokio::task::spawn_blocking(move || use_case.remove(&PathBuf::from(path)))
        .await
        .map_err(|error| error.to_string())?
        .map(paths_to_strings)
        .map_err(|error| error.to_string())
}

/// Plugins WASM Tier 2 découverts (docs/adr/0009), activés ou non — l'écran Réglages affiche un bandeau
/// "non vérifié" pour chacun avant toute activation.
#[tauri::command]
pub async fn list_available_plugins(
    state: State<'_, AppState>,
) -> Result<Vec<PluginDescriptor>, String> {
    let use_case = state.manage_plugins.clone();
    tokio::task::spawn_blocking(move || use_case.list_available())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn list_enabled_plugins(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let use_case = state.manage_plugins.clone();
    tokio::task::spawn_blocking(move || use_case.list_enabled())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

/// Remplace l'ensemble des plugins activés (effet immédiat, docs/adr/0009) — jamais un plugin actif sans
/// action explicite de l'utilisateur sur cet écran.
#[tauri::command]
pub async fn set_enabled_plugins(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<Vec<String>, String> {
    let use_case = state.manage_plugins.clone();
    tokio::task::spawn_blocking(move || use_case.set_enabled(ids))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

/// Profils de scan nommés et réutilisables (docs/09-roadmap-v2.md Phase 10).
#[tauri::command]
pub async fn list_scan_profiles(state: State<'_, AppState>) -> Result<Vec<ScanProfile>, String> {
    let use_case = state.manage_scan_profiles.clone();
    tokio::task::spawn_blocking(move || use_case.list())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn save_scan_profile(
    state: State<'_, AppState>,
    profile: ScanProfile,
) -> Result<Vec<ScanProfile>, String> {
    let use_case = state.manage_scan_profiles.clone();
    tokio::task::spawn_blocking(move || use_case.save(profile))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn delete_scan_profile(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<ScanProfile>, String> {
    let use_case = state.manage_scan_profiles.clone();
    tokio::task::spawn_blocking(move || use_case.delete(&name))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

/// Préférence globale de suppression (V3 Axe 4, docs/11-roadmap-v3.md Phase 5).
#[tauri::command]
pub async fn get_deletion_behavior(
    state: State<'_, AppState>,
) -> Result<DeletionBehavior, String> {
    let use_case = state.manage_deletion_behavior.clone();
    tokio::task::spawn_blocking(move || use_case.get())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn set_deletion_behavior(
    state: State<'_, AppState>,
    behavior: DeletionBehavior,
) -> Result<DeletionBehavior, String> {
    let use_case = state.manage_deletion_behavior.clone();
    tokio::task::spawn_blocking(move || use_case.set(behavior))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}
