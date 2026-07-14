//! Commandes Tauri de scan (docs/02-architecture.md §6). Adaptateurs fins : désérialisent l'entrée,
//! appellent `ScanWorkspaceUseCase`, sérialisent la sortie/erreur — aucune logique métier ici.
//!
//! `start_scan` retourne immédiatement un `scan_handle` (identifiant de corrélation propre à cette
//! couche, distinct du `ScanSessionId` du domaine connu seulement après le premier `ScanEvent`) puis
//! poursuit le scan en tâche de fond, relayant la progression coalescée via `scan://progress/{handle}` et
//! le résultat final via `scan://result/{handle}` (ou `scan://scan-error/{handle}` en cas d'échec).
//! `cancel_scan` signale l'annulation via le `CancellationToken` enregistré pour ce `scan_handle`.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

use wg_domain::entities::ScanOptions;
use wg_domain::ports::ScanEventSink;
use wg_domain::CancellationToken;

use crate::events::scan_event_bridge::TauriScanEventBridge;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartScanRequest {
    pub path: String,
    #[serde(default)]
    pub follow_symlinks: bool,
    #[serde(default)]
    pub dry_run: bool,
    /// Reprend depuis un point de reprise existant pour ce chemin s'il y en a un (Phase 7) — sans effet
    /// la première fois qu'un chemin est scanné.
    #[serde(default)]
    pub resume: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartScanResponse {
    pub scan_handle: String,
}

#[tauri::command]
pub async fn start_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    request: StartScanRequest,
) -> Result<StartScanResponse, String> {
    let scan_handle = Uuid::new_v4().to_string();
    let cancellation = CancellationToken::new();

    state
        .active_scans
        .lock()
        .await
        .insert(scan_handle.clone(), cancellation.clone());

    let options = ScanOptions {
        follow_symlinks: request.follow_symlinks,
        dry_run: request.dry_run,
        ..ScanOptions::default()
    };
    let roots = vec![PathBuf::from(request.path)];

    let progress_sink: Arc<dyn ScanEventSink> =
        Arc::new(TauriScanEventBridge::new(app.clone(), scan_handle.clone()));

    let app_for_task = app.clone();
    let handle_for_task = scan_handle.clone();
    let resume = request.resume;
    let dry_run = request.dry_run;
    let scan_workspace = state.scan_workspace.clone();
    let scan_workspace_dry_run = state.scan_workspace_dry_run.clone();
    let resume_scan = state.resume_scan.clone();
    let resume_scan_dry_run = state.resume_scan_dry_run.clone();
    tokio::spawn(async move {
        let result = if resume {
            let use_case = if dry_run {
                resume_scan_dry_run
            } else {
                resume_scan
            };
            use_case
                .execute(roots, options, cancellation, Some(progress_sink))
                .await
        } else {
            let use_case = if dry_run {
                scan_workspace_dry_run
            } else {
                scan_workspace
            };
            use_case
                .execute_with_progress(roots, options, cancellation, Some(progress_sink))
                .await
        };

        if let Some(state) = app_for_task.try_state::<AppState>() {
            state.active_scans.lock().await.remove(&handle_for_task);
        }

        match result {
            Ok(outcome) => {
                let channel = format!("scan://result/{handle_for_task}");
                if let Err(error) = app_for_task.emit(&channel, &outcome) {
                    tracing::warn!(%error, channel, "émission du résultat de scan échouée");
                }
            }
            Err(error) => {
                let channel = format!("scan://scan-error/{handle_for_task}");
                if let Err(emit_error) = app_for_task.emit(&channel, error.to_string()) {
                    tracing::warn!(%emit_error, channel, "émission de l'erreur de scan échouée");
                }
            }
        }
    });

    Ok(StartScanResponse { scan_handle })
}

#[tauri::command]
pub async fn cancel_scan(state: State<'_, AppState>, scan_handle: String) -> Result<(), String> {
    if let Some(token) = state.active_scans.lock().await.get(&scan_handle) {
        token.cancel();
    }
    Ok(())
}
