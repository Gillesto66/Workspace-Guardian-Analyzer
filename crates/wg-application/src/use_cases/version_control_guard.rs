//! Interrogation du gestionnaire de versions partagée par le scan, les règles personnalisées et la
//! suppression (docs/adr/0019).

use std::path::PathBuf;
use std::sync::Arc;

use wg_domain::entities::CleanupCandidate;
use wg_domain::ports::{TrackingStatus, VersionControlPort};
use wg_domain::services::apply_tracking_status;
use wg_domain::value_objects::RiskLevel;

/// Une panne du port vaut `Unknown` pour tous les chemins : jamais un feu vert par défaut.
pub(super) async fn tracking_statuses(
    version_control: &Arc<dyn VersionControlPort>,
    paths: &[PathBuf],
) -> Vec<TrackingStatus> {
    match version_control.tracking_status(paths).await {
        Ok(statuses) if statuses.len() == paths.len() => statuses,
        Ok(_) => vec![TrackingStatus::Unknown; paths.len()],
        Err(error) => {
            tracing::warn!(%error, "gestionnaire de versions injoignable, candidats à revoir");
            vec![TrackingStatus::Unknown; paths.len()]
        }
    }
}

/// Relève le risque des candidats suivis et renvoie leur taille cumulée, à retirer de l'espace
/// récupérable. Les candidats déjà `HighRisk` ne sont pas interrogés : leur risque ne peut plus monter, et
/// les agrégats bruts (un par dossier non reconnu) sont de loin les plus nombreux.
pub(super) async fn raise_tracked_candidates(
    version_control: &Arc<dyn VersionControlPort>,
    candidates: &mut [CleanupCandidate],
) -> u64 {
    let mut concerned: Vec<&mut CleanupCandidate> = candidates
        .iter_mut()
        .filter(|candidate| candidate.risk < RiskLevel::HighRisk)
        .collect();
    let paths: Vec<PathBuf> = concerned
        .iter()
        .map(|candidate| candidate.path.clone())
        .collect();
    let statuses = tracking_statuses(version_control, &paths).await;
    let mut tracked_bytes = 0_u64;
    for (candidate, status) in concerned.iter_mut().zip(statuses) {
        if matches!(status, TrackingStatus::Tracked { .. }) {
            tracked_bytes = tracked_bytes.saturating_add(candidate.size.0);
        }
        apply_tracking_status(candidate, status);
    }
    tracked_bytes
}
