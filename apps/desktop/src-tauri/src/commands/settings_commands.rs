//! Commandes Tauri de favoris/exclusions (docs/02-architecture.md §6). Consommées par l'écran Results
//! (bascule favori/exclusion sur un candidat, docs/07-tests-acceptation.md §5) et par l'écran Settings
//! (liste des exclusions actives). `ManageFavoritesUseCase`/`ManageExclusionsUseCase` sont synchrones
//! (I/O fichier via `wg-infra-config`) : enveloppés dans `spawn_blocking` pour ne jamais bloquer le
//! runtime async de Tauri.

use std::path::PathBuf;

use tauri::State;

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
