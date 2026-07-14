//! Commande Tauri de génération de rapport (Phase 4/5, docs/06-roadmap.md). Adaptateur fin autour de
//! `GenerateReportUseCase` (synchrone : rendu en mémoire, aucune I/O — enveloppé dans `spawn_blocking`
//! par cohérence avec les autres commandes). `write_text_file` est un point d'écriture minimal et ciblé
//! (jamais un plugin `fs` générique, docs/02 §4.6) : le chemin provient toujours d'une boîte de dialogue
//! native contrôlée par l'utilisateur (`@tauri-apps/plugin-dialog`), jamais d'un chemin arbitraire.

use serde::Deserialize;
use tauri::State;

use wg_application::use_cases::ReportFormat;
use wg_domain::entities::{CleanupCandidate, ScanSession};

use crate::state::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormatArg {
    Json,
    Csv,
    Html,
}

impl From<ReportFormatArg> for ReportFormat {
    fn from(format: ReportFormatArg) -> Self {
        match format {
            ReportFormatArg::Json => ReportFormat::Json,
            ReportFormatArg::Csv => ReportFormat::Csv,
            ReportFormatArg::Html => ReportFormat::Html,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateReportRequest {
    pub format: ReportFormatArg,
    pub session: ScanSession,
    pub candidates: Vec<CleanupCandidate>,
}

#[tauri::command]
pub async fn generate_report(
    state: State<'_, AppState>,
    request: GenerateReportRequest,
) -> Result<String, String> {
    let use_case = state.generate_report.clone();
    tokio::task::spawn_blocking(move || {
        use_case.execute(request.format.into(), &request.session, &request.candidates)
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn write_text_file(path: String, content: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || std::fs::write(path, content))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}
