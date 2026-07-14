//! Commande Tauri de consultation de l'historique (docs/02-architecture.md §6, feature `history`).
//! `LoadHistoryUseCase::execute` est synchrone (lecture JSONL via `wg-infra-history`) : enveloppée dans
//! `spawn_blocking` pour ne jamais bloquer le runtime async de Tauri.

use serde::Deserialize;
use tauri::State;

use wg_domain::ports::{CleanupHistoryEntry, HistoryFilter};
use wg_domain::value_objects::ScanSessionId;

use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListHistoryRequest {
    pub session_id: Option<String>,
}

#[tauri::command]
pub async fn list_history(
    state: State<'_, AppState>,
    request: ListHistoryRequest,
) -> Result<Vec<CleanupHistoryEntry>, String> {
    let use_case = state.load_history.clone();
    let filter = HistoryFilter {
        session_id: request
            .session_id
            .and_then(|id| id.parse().ok())
            .map(ScanSessionId),
    };

    tokio::task::spawn_blocking(move || use_case.execute(filter))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}
