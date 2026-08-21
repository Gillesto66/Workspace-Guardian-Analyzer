//! Commande Tauri du mode System Plus (V3, docs/adr/0015) : énumère les résidus d'applications avec
//! preuve croisée. Jamais de scan implicite d'un autre mode, jamais de suppression — un simple appel de
//! lecture, comme `get_workspace_dashboard`.

use tauri::State;
use wg_domain::entities::CleanupCandidate;

use crate::state::AppState;

#[tauri::command]
pub async fn scan_system_residues(
    state: State<'_, AppState>,
) -> Result<Vec<CleanupCandidate>, String> {
    state
        .scan_system_residues
        .execute()
        .await
        .map_err(|error| error.to_string())
}
