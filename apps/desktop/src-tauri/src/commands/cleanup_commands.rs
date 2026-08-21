//! Commande Tauri de suppression sécurisée (Phase 6, docs/06-roadmap.md). Adaptateur fin : construit
//! une `CleanupRequest` à partir du DTO reçu, appelle la variante réelle ou dry-run
//! d'`ExecuteCleanupUseCase` selon la requête (ADR 0005 — jamais une branche dans le Use Case), retourne
//! l'entrée d'historique produite.

use std::collections::HashSet;

use serde::Deserialize;
use tauri::State;

use wg_application::use_cases::CleanupRequest;
use wg_domain::entities::CleanupCandidate;
use wg_domain::ports::CleanupHistoryEntry;
use wg_domain::value_objects::{CandidateId, DeletionStrategy, ScanSessionId};

use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteCleanupRequest {
    pub session_id: String,
    pub items: Vec<CleanupCandidate>,
    pub reviewed_candidate_ids: Vec<String>,
    pub dry_run: bool,
    /// Choix explicite Trash/Permanent pour ce nettoyage (V3 Axe 4) — `None`/absent conserve le
    /// comportement historique (repli automatique trash→permanent).
    #[serde(default)]
    pub deletion_strategy: Option<DeletionStrategy>,
}

#[tauri::command]
pub async fn execute_cleanup(
    state: State<'_, AppState>,
    request: ExecuteCleanupRequest,
) -> Result<CleanupHistoryEntry, String> {
    let use_case = if request.dry_run {
        state.execute_cleanup_dry_run.clone()
    } else {
        state.execute_cleanup.clone()
    };

    let session_id = ScanSessionId(
        request
            .session_id
            .parse()
            .map_err(|_| "session_id invalide".to_string())?,
    );

    let reviewed_candidate_ids: HashSet<CandidateId> = request
        .reviewed_candidate_ids
        .into_iter()
        .filter_map(|id| id.parse().ok().map(CandidateId))
        .collect();

    use_case
        .execute(CleanupRequest {
            session_id,
            items: request.items,
            reviewed_candidate_ids,
            deletion_strategy: request.deletion_strategy,
        })
        .await
        .map_err(|error| error.to_string())
}
