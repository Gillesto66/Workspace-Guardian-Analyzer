//! Commandes Tauri du mode Custom Cleanup (V3, docs/adr/0016) : CRUD des règles utilisateur
//! (`ManageCustomRulesUseCase`, synchrone, `spawn_blocking`) et aperçu d'une règle
//! (`EvaluateCustomRuleUseCase`, async — parcours disque). Jamais de suppression directe ici : l'aperçu
//! retourne des `CleanupCandidate`, la suppression effective passe par `execute_cleanup` comme les autres
//! modes.

use tauri::State;
use wg_domain::entities::{CleanupCandidate, CustomRule};

use crate::state::AppState;

#[tauri::command]
pub async fn list_custom_rules(state: State<'_, AppState>) -> Result<Vec<CustomRule>, String> {
    let use_case = state.manage_custom_rules.clone();
    tokio::task::spawn_blocking(move || use_case.list())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn save_custom_rule(
    state: State<'_, AppState>,
    rule: CustomRule,
) -> Result<Vec<CustomRule>, String> {
    let use_case = state.manage_custom_rules.clone();
    tokio::task::spawn_blocking(move || use_case.save(rule))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn delete_custom_rule(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<CustomRule>, String> {
    let use_case = state.manage_custom_rules.clone();
    tokio::task::spawn_blocking(move || use_case.delete(&id))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

/// Aperçu d'une règle (jamais persistée par cet appel, la règle est fournie telle quelle par le
/// formulaire) — permet de prévisualiser avant même d'enregistrer (mission V3 §10, "aperçu obligatoire").
#[tauri::command]
pub async fn evaluate_custom_rule(
    state: State<'_, AppState>,
    rule: CustomRule,
) -> Result<Vec<CleanupCandidate>, String> {
    state
        .evaluate_custom_rule
        .execute(&rule)
        .await
        .map_err(|error| error.to_string())
}
