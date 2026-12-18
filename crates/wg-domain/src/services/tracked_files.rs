//! Relèvement du risque des candidats suivis par le gestionnaire de versions (docs/adr/0019).

use crate::entities::CleanupCandidate;
use crate::ports::TrackingStatus;
use crate::value_objects::RiskLevel;

/// Un candidat contenant des fichiers suivis devient `HighRisk` ; un statut inconnu retire seulement la
/// pré-sélection (`ReviewRecommended`). Le risque n'est jamais abaissé.
pub fn apply_tracking_status(candidate: &mut CleanupCandidate, status: TrackingStatus) {
    let (minimum_risk, note) = match status {
        TrackingStatus::NotTracked => return,
        TrackingStatus::Tracked { files } => (
            RiskLevel::HighRisk,
            format!("contient {files} fichier(s) suivi(s) par Git"),
        ),
        TrackingStatus::Unknown => (
            RiskLevel::ReviewRecommended,
            "suivi Git impossible à vérifier".to_string(),
        ),
    };
    candidate.risk = candidate.risk.most_restrictive(minimum_risk);
    candidate.description = format!("{} — {note}", candidate.description);
}

/// Motif de refus juste avant suppression, pour un candidat dont le risque affiché ne signalait pas les
/// fichiers suivis (par exemple une analyse antérieure à un `git add`).
pub fn deletion_refusal(risk: RiskLevel, status: TrackingStatus) -> Option<String> {
    match (risk, status) {
        (RiskLevel::Safe | RiskLevel::ReviewRecommended, TrackingStatus::Tracked { files }) => {
            Some(format!(
                "{files} fichier(s) suivi(s) par Git dans ce chemin — suppression refusée, relancer \
                 l'analyse"
            ))
        }
        (RiskLevel::Safe, TrackingStatus::Unknown) => Some(
            "suivi Git impossible à vérifier — suppression refusée sans revue individuelle"
                .to_string(),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use super::*;
    use crate::entities::{CandidateKind, CandidateOrigin, CleanupCategory};
    use crate::value_objects::{CandidateId, Confidence, FileSize};

    fn candidate(risk: RiskLevel) -> CleanupCandidate {
        CleanupCandidate {
            id: CandidateId::new(),
            path: PathBuf::from("/workspace/node_modules"),
            kind: CandidateKind::Directory,
            size: FileSize::bytes(1),
            origin: CandidateOrigin::RawSizeAggregate,
            risk,
            confidence: Confidence::new(1.0),
            category: CleanupCategory::Other,
            last_modified: SystemTime::now(),
            description: "Dépendances".into(),
            is_excluded_permanently: false,
            is_favorite: false,
        }
    }

    #[test]
    fn tracked_files_raise_the_risk_and_explain_why() {
        let mut tracked = candidate(RiskLevel::Safe);
        apply_tracking_status(&mut tracked, TrackingStatus::Tracked { files: 3 });
        assert_eq!(tracked.risk, RiskLevel::HighRisk);
        assert!(tracked.description.contains("3 fichier(s) suivi(s)"));
    }

    #[test]
    fn unknown_status_only_removes_the_preselection() {
        let mut safe = candidate(RiskLevel::Safe);
        apply_tracking_status(&mut safe, TrackingStatus::Unknown);
        assert_eq!(safe.risk, RiskLevel::ReviewRecommended);

        let mut advanced = candidate(RiskLevel::Advanced);
        apply_tracking_status(&mut advanced, TrackingStatus::Unknown);
        assert_eq!(advanced.risk, RiskLevel::Advanced);
    }

    #[test]
    fn untracked_candidates_are_left_untouched() {
        let mut safe = candidate(RiskLevel::Safe);
        apply_tracking_status(&mut safe, TrackingStatus::NotTracked);
        assert_eq!(safe.risk, RiskLevel::Safe);
        assert_eq!(safe.description, "Dépendances");
    }

    #[test]
    fn deletion_is_refused_unless_the_risk_already_warned_the_user() {
        let tracked = TrackingStatus::Tracked { files: 1 };
        assert!(deletion_refusal(RiskLevel::Safe, tracked).is_some());
        assert!(deletion_refusal(RiskLevel::ReviewRecommended, tracked).is_some());
        assert!(deletion_refusal(RiskLevel::HighRisk, tracked).is_none());
        assert!(deletion_refusal(RiskLevel::Safe, TrackingStatus::Unknown).is_some());
        assert!(deletion_refusal(RiskLevel::ReviewRecommended, TrackingStatus::Unknown).is_none());
        assert!(deletion_refusal(RiskLevel::Safe, TrackingStatus::NotTracked).is_none());
    }
}
