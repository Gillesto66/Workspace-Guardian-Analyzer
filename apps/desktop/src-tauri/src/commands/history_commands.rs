//! Commande Tauri de consultation de l'historique (docs/02-architecture.md §6, feature `history`).
//! `LoadHistoryUseCase::execute` est synchrone (lecture JSONL via `wg-infra-history`) : enveloppée dans
//! `spawn_blocking` pour ne jamais bloquer le runtime async de Tauri.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;

use wg_domain::ports::{CleanupHistoryEntry, HistoryFilter, TrashLocation};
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

/// Résultat renvoyé au frontend après une tentative de localisation (Phase 14, docs/adr/0012) — jamais le
/// chemin réel lui-même (inutile : la fenêtre de l'explorateur de fichiers, ouverte par cette même
/// commande, le montre déjà) ; seulement de quoi choisir le message à afficher.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LocateInTrashResult {
    Located,
    TrashRootOnly,
    NotFound,
}

/// Localise un élément d'historique précédemment déplacé vers la corbeille et ouvre l'explorateur de
/// fichiers du système à son emplacement (Phase 14, docs/adr/0012). `TrashPort::locate_in_trash` ne fait
/// que retourner une donnée (`wg-cli` dépend aussi de `TrashPort`, sans jamais dépendre de Tauri) —
/// l'ouverture réelle de l'explorateur (`tauri_plugin_opener`) est donc effectuée ici, la seule couche du
/// workspace à dépendre de ce plugin.
#[tauri::command]
pub async fn locate_in_trash(
    state: State<'_, AppState>,
    path: String,
) -> Result<LocateInTrashResult, String> {
    let trash = state.trash.clone();
    let original_path = PathBuf::from(path);

    let location = trash
        .locate_in_trash(&original_path)
        .await
        .map_err(|error| error.to_string())?;

    match location {
        TrashLocation::ExactItem(path) => {
            tauri_plugin_opener::reveal_item_in_dir(&path).map_err(|error| error.to_string())?;
            Ok(LocateInTrashResult::Located)
        }
        TrashLocation::TrashRootOnly(path) => {
            tauri_plugin_opener::open_path(path, None::<&str>)
                .map_err(|error| error.to_string())?;
            Ok(LocateInTrashResult::TrashRootOnly)
        }
        TrashLocation::NotFound => Ok(LocateInTrashResult::NotFound),
    }
}
