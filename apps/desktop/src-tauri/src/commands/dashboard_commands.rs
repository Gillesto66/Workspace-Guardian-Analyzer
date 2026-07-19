//! Commande Tauri du tableau de bord multi-workspace (docs/09-roadmap-v2.md Phase 15, docs/adr/0013).
//! `WorkspaceDashboardUseCase::execute` est synchrone (lecture JSON + JSONL) : enveloppée dans
//! `spawn_blocking` pour ne jamais bloquer le runtime async de Tauri, même convention que les autres
//! commandes de lecture.

use tauri::State;

use wg_domain::services::WorkspaceSummary;

use crate::state::AppState;

#[tauri::command]
pub async fn get_workspace_dashboard(
    state: State<'_, AppState>,
) -> Result<Vec<WorkspaceSummary>, String> {
    let use_case = state.workspace_dashboard.clone();

    tokio::task::spawn_blocking(move || use_case.execute())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}
