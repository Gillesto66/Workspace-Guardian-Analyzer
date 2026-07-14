//! Export JSON (docs/06-roadmap.md Phase 4) : sérialisation directe de la session et des candidats, pas
//! de transformation intermédiaire — le format reflète exactement le modèle de domaine.

use serde::Serialize;

use wg_domain::entities::{CleanupCandidate, ScanSession};
use wg_domain::errors::DomainError;

#[derive(Serialize)]
struct JsonReport<'a> {
    session: &'a ScanSession,
    candidates: &'a [CleanupCandidate],
}

pub fn generate(
    session: &ScanSession,
    candidates: &[CleanupCandidate],
) -> Result<String, DomainError> {
    serde_json::to_string_pretty(&JsonReport {
        session,
        candidates,
    })
    .map_err(|error| DomainError::Unexpected(error.to_string()))
}
