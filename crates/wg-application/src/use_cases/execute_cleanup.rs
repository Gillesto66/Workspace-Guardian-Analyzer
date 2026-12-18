//! Use Case de suppression sécurisée (Phase 6, docs/06-roadmap.md). Dernier maillon du flux de sécurité
//! détaillé en docs/02-architecture.md §9 : re-vérification d'état juste avant l'action, jamais de
//! suppression d'un chemin `HARD_DENYLIST`, jamais de candidat ReviewRecommended/Advanced/HighRisk non
//! individuellement revu,
//! journalisation systématique.
//!
//! Le mode dry-run n'est jamais une branche `if` ici (ADR 0005) : `trash` est injecté par la composition
//! root (`SystemTrash` réelle ou `DryRunFileSystemDecorator` qui simule) — ce Use Case appelle toujours le
//! même port de la même façon. Seul `dry_run` (métadonnée de traçabilité, pas de logique) distingue les
//! deux dans l'entrée d'historique produite.

use std::collections::HashSet;
use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use wg_domain::entities::{CandidateKind, CleanupCandidate, EntryKind};
use wg_domain::ports::{
    CleanupHistoryEntry, CleanupHistoryItem, CleanupOutcome, FileSystemPort, HistoryRepositoryPort,
    TrackingStatus, TrashPort, VersionControlPort,
};
use wg_domain::services::deletion_refusal;
use wg_domain::services::rules_engine::touches_denylisted_component;
use wg_domain::value_objects::{CandidateId, DeletionStrategy, FileSize, RiskLevel, ScanSessionId};
use wg_domain::DomainError;

use super::version_control_guard::tracking_statuses;
use crate::errors::ApplicationResult;

/// Requête de suppression : `items` est le sous-ensemble de candidats sélectionnés par l'utilisateur (état
/// capté au moment du scan — sert de référence pour la re-vérification). `reviewed_candidate_ids` porte les
/// candidats ReviewRecommended/Advanced/HighRisk explicitement passés par la revue individuelle obligatoire
/// côté UI ; tout candidat ReviewRecommended/Advanced/HighRisk absent de cet ensemble est refusé, jamais
/// traité en silence.
pub struct CleanupRequest {
    pub session_id: ScanSessionId,
    pub items: Vec<CleanupCandidate>,
    pub reviewed_candidate_ids: HashSet<CandidateId>,
    /// Choix explicite Trash/Permanent pour ce nettoyage (V3 Axe 4, docs/11-roadmap-v3.md Phase 5) —
    /// `None` préserve le comportement historique V1/V2 (repli automatique trash→permanent).
    pub deletion_strategy: Option<DeletionStrategy>,
}

pub struct ExecuteCleanupUseCase {
    file_system: Arc<dyn FileSystemPort>,
    trash: Arc<dyn TrashPort>,
    history: Arc<dyn HistoryRepositoryPort>,
    dry_run: bool,
    version_control: Option<Arc<dyn VersionControlPort>>,
}

impl ExecuteCleanupUseCase {
    pub fn new(
        file_system: Arc<dyn FileSystemPort>,
        trash: Arc<dyn TrashPort>,
        history: Arc<dyn HistoryRepositoryPort>,
        dry_run: bool,
    ) -> Self {
        Self {
            file_system,
            trash,
            history,
            dry_run,
            version_control: None,
        }
    }

    /// Additif (docs/adr/0019) : sans cet appel, le suivi Git n'est pas vérifié.
    pub fn with_version_control(mut self, version_control: Arc<dyn VersionControlPort>) -> Self {
        self.version_control = Some(version_control);
        self
    }

    pub async fn execute(&self, request: CleanupRequest) -> ApplicationResult<CleanupHistoryEntry> {
        let disk_usage_before = request.items.iter().fold(FileSize::ZERO, |total, item| {
            total.saturating_add(item.size)
        });

        let mut items = Vec::with_capacity(request.items.len());
        let mut total_reclaimed = FileSize::ZERO;

        // Revérifié au dernier moment : un `git add` a pu avoir lieu depuis l'analyse.
        let statuses = match &self.version_control {
            Some(version_control) => {
                let paths: Vec<_> = request.items.iter().map(|item| item.path.clone()).collect();
                tracking_statuses(version_control, &paths).await
            }
            None => vec![TrackingStatus::NotTracked; request.items.len()],
        };

        for (candidate, tracking) in request.items.iter().zip(statuses) {
            let outcome = self
                .process_one(
                    candidate,
                    tracking,
                    &request.reviewed_candidate_ids,
                    request.deletion_strategy,
                )
                .await;
            if matches!(
                outcome,
                CleanupOutcome::MovedToTrash | CleanupOutcome::DeletedPermanently
            ) {
                total_reclaimed = total_reclaimed.saturating_add(candidate.size);
            }
            items.push(CleanupHistoryItem {
                path: candidate.path.clone(),
                size: candidate.size,
                origin: candidate.origin.clone(),
                outcome,
            });
        }

        let entry = CleanupHistoryEntry {
            id: Uuid::new_v4(),
            session_id: request.session_id,
            executed_at: Utc::now(),
            dry_run: self.dry_run,
            items,
            total_reclaimed,
            disk_usage_before,
            // Ré-mesure réelle de l'espace disque post-suppression (doc04 §8) : action distincte, différée
            // (coût d'un nouveau scan), volontairement hors périmètre de ce Use Case synchronous.
            disk_usage_after: None,
        };

        self.history.record(&entry)?;
        Ok(entry)
    }

    async fn process_one(
        &self,
        candidate: &CleanupCandidate,
        tracking: TrackingStatus,
        reviewed_candidate_ids: &HashSet<CandidateId>,
        deletion_strategy: Option<DeletionStrategy>,
    ) -> CleanupOutcome {
        if touches_denylisted_component(&candidate.path) {
            return CleanupOutcome::Failed {
                reason: "chemin protégé (HARD_DENYLIST) — suppression refusée".to_string(),
            };
        }

        if candidate.risk != RiskLevel::Safe && !reviewed_candidate_ids.contains(&candidate.id) {
            return CleanupOutcome::Failed {
                reason: "revue individuelle requise avant suppression (risque ReviewRecommended/Advanced/HighRisk)"
                    .to_string(),
            };
        }

        if let Some(reason) = deletion_refusal(candidate.risk, tracking) {
            return CleanupOutcome::Failed { reason };
        }

        match self.file_system.metadata(&candidate.path).await {
            Err(DomainError::PathNotFound { .. }) => return CleanupOutcome::SkippedStateChanged,
            Err(error) => {
                return CleanupOutcome::Failed {
                    reason: error.to_string(),
                }
            }
            Ok(metadata) => {
                let kind_still_matches = matches!(
                    (metadata.kind, candidate.kind),
                    (EntryKind::Directory, CandidateKind::Directory)
                        | (EntryKind::File, CandidateKind::File)
                );
                if !kind_still_matches {
                    return CleanupOutcome::SkippedStateChanged;
                }

                // `metadata().size` d'un répertoire est la taille brute de l'entrée OS (ex. 4096 octets),
                // pas l'agrégat récursif calculé au scan (`candidate.size`) — les deux ne sont jamais
                // comparables. Seuls les candidats de type fichier ont une taille/mtime directement
                // comparable à ce que `FileSystemPort::metadata` renvoie ; un répertoire n'est re-vérifié
                // que par son existence et son type, pas par sa taille agrégée (qui nécessiterait un
                // nouveau parcours récursif, hors périmètre d'une simple re-vérification pré-suppression).
                if candidate.kind == CandidateKind::File
                    && (metadata.size != candidate.size
                        || metadata.modified != candidate.last_modified)
                {
                    return CleanupOutcome::SkippedStateChanged;
                }
            }
        }

        let path = std::slice::from_ref(&candidate.path);
        match deletion_strategy {
            Some(DeletionStrategy::PermanentDelete) => {
                match self.trash.delete_permanently(path).await {
                    Ok(()) => CleanupOutcome::DeletedPermanently,
                    Err(error) => CleanupOutcome::Failed {
                        reason: error.to_string(),
                    },
                }
            }
            Some(DeletionStrategy::MoveToTrash) => {
                if self.trash.is_available_for(&candidate.path) {
                    match self.trash.move_to_trash(path).await {
                        Ok(_) => CleanupOutcome::MovedToTrash,
                        Err(error) => CleanupOutcome::Failed {
                            reason: error.to_string(),
                        },
                    }
                } else {
                    // Corbeille explicitement demandée mais indisponible : jamais un repli silencieux
                    // vers la suppression définitive quand l'utilisateur a exigé la corbeille (V3 Axe 4).
                    CleanupOutcome::Failed {
                        reason:
                            "corbeille indisponible pour ce chemin — suppression annulée (Move to \
                                 Trash exigé explicitement)"
                                .to_string(),
                    }
                }
            }
            None => {
                // Comportement historique V1/V2, préservé : corbeille si disponible, repli automatique
                // vers la suppression définitive sinon (aucun choix explicite transmis par l'appelant).
                if self.trash.is_available_for(&candidate.path) {
                    match self.trash.move_to_trash(path).await {
                        Ok(_) => CleanupOutcome::MovedToTrash,
                        Err(error) => CleanupOutcome::Failed {
                            reason: error.to_string(),
                        },
                    }
                } else {
                    match self.trash.delete_permanently(path).await {
                        Ok(()) => CleanupOutcome::DeletedPermanently,
                        Err(error) => CleanupOutcome::Failed {
                            reason: error.to_string(),
                        },
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex as StdMutex;

    use wg_domain::entities::{CandidateKind, CandidateOrigin, CleanupCategory};
    use wg_domain::ports::TrashReceipt;
    use wg_domain::value_objects::{CandidateId, Confidence, DeletionStrategy, FileSize};
    use wg_testkit::in_memory_fs::InMemoryFileSystem;

    use super::*;

    /// Double de test minimal de `HistoryRepositoryPort` : capture les entrées en mémoire, sans dépendre
    /// d'un adaptateur d'infrastructure — cohérent avec l'absence totale d'I/O dans les tests applicatifs.
    #[derive(Default)]
    struct InMemoryHistory {
        entries: StdMutex<Vec<CleanupHistoryEntry>>,
    }

    impl HistoryRepositoryPort for InMemoryHistory {
        fn record(&self, entry: &CleanupHistoryEntry) -> Result<(), DomainError> {
            self.entries.lock().unwrap().push(entry.clone());
            Ok(())
        }

        fn list(
            &self,
            _filter: &wg_domain::ports::HistoryFilter,
        ) -> Result<Vec<CleanupHistoryEntry>, DomainError> {
            Ok(self.entries.lock().unwrap().clone())
        }
    }

    async fn candidate_for(
        fs: &InMemoryFileSystem,
        path: &str,
        risk: RiskLevel,
    ) -> CleanupCandidate {
        let metadata = fs
            .metadata(std::path::Path::new(path))
            .await
            .expect("path must exist in the fixture");
        let kind = match metadata.kind {
            EntryKind::Directory => CandidateKind::Directory,
            _ => CandidateKind::File,
        };
        CleanupCandidate {
            id: CandidateId::new(),
            path: PathBuf::from(path),
            kind,
            size: metadata.size,
            origin: CandidateOrigin::EcosystemRule {
                ecosystem_id: "nodejs".to_string(),
                trigger_file: PathBuf::from("package.json"),
                rule_target_id: "node_modules".to_string(),
            },
            risk,
            confidence: Confidence::new(1.0),
            category: CleanupCategory::Dependencies,
            last_modified: metadata.modified,
            description: "candidat de test".to_string(),
            is_excluded_permanently: false,
            is_favorite: false,
        }
    }

    fn use_case(
        fs: Arc<InMemoryFileSystem>,
        history: Arc<InMemoryHistory>,
    ) -> ExecuteCleanupUseCase {
        ExecuteCleanupUseCase::new(fs.clone(), fs, history, false)
    }

    #[tokio::test]
    async fn a_successful_cleanup_moves_the_candidate_to_trash_and_records_history() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/node_modules/pkg/index.js", 1_000);
        let candidate = candidate_for(&fs, "root/node_modules", RiskLevel::Safe).await;

        let history = Arc::new(InMemoryHistory::default());
        let use_case = use_case(fs, history.clone());

        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate.clone()],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert_eq!(entry.items.len(), 1);
        assert!(matches!(
            entry.items[0].outcome,
            CleanupOutcome::MovedToTrash
        ));
        assert_eq!(entry.total_reclaimed, candidate.size);
        assert_eq!(history.list(&Default::default()).unwrap().len(), 1);
    }

    struct EverythingTracked;

    #[async_trait::async_trait]
    impl VersionControlPort for EverythingTracked {
        async fn tracking_status(
            &self,
            paths: &[PathBuf],
        ) -> Result<Vec<TrackingStatus>, DomainError> {
            Ok(vec![TrackingStatus::Tracked { files: 2 }; paths.len()])
        }
    }

    #[tokio::test]
    async fn a_safe_candidate_tracked_since_the_scan_is_refused_even_when_reviewed() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/node_modules/pkg/index.js", 1_000);
        let candidate = candidate_for(&fs, "root/node_modules", RiskLevel::Safe).await;
        let use_case = use_case(fs.clone(), Arc::new(InMemoryHistory::default()))
            .with_version_control(Arc::new(EverythingTracked));

        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                reviewed_candidate_ids: HashSet::from([candidate.id]),
                items: vec![candidate.clone()],
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            &entry.items[0].outcome,
            CleanupOutcome::Failed { reason } if reason.contains("Git")
        ));
        assert!(fs.metadata(&candidate.path).await.is_ok());
    }

    #[tokio::test]
    async fn a_candidate_whose_size_changed_since_the_scan_is_skipped_not_deleted() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/build/output.bin", 1_000);
        let candidate = candidate_for(&fs, "root/build/output.bin", RiskLevel::Safe).await;

        // Le fichier grossit entre le scan et la tentative de suppression.
        fs.insert_file("root/build/output.bin", 5_000);

        let use_case = use_case(fs, Arc::new(InMemoryHistory::default()));
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            entry.items[0].outcome,
            CleanupOutcome::SkippedStateChanged
        ));
        assert_eq!(entry.total_reclaimed, FileSize::ZERO);
    }

    #[tokio::test]
    async fn a_candidate_removed_since_the_scan_is_skipped_not_treated_as_a_failure() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/cache/entry", 42);
        let candidate = candidate_for(&fs, "root/cache/entry", RiskLevel::Safe).await;

        // Supprimé par un tiers process entre le scan et la tentative de suppression.
        fs.delete_permanently(std::slice::from_ref(&candidate.path))
            .await
            .expect("setup delete must succeed");

        let use_case = use_case(fs, Arc::new(InMemoryHistory::default()));
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            entry.items[0].outcome,
            CleanupOutcome::SkippedStateChanged
        ));
    }

    #[tokio::test]
    async fn a_caution_candidate_without_individual_review_is_refused() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/dist/bundle.js", 2_000);
        let candidate =
            candidate_for(&fs, "root/dist/bundle.js", RiskLevel::ReviewRecommended).await;

        let use_case = use_case(fs, Arc::new(InMemoryHistory::default()));
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            &entry.items[0].outcome,
            CleanupOutcome::Failed { .. }
        ));
    }

    #[tokio::test]
    async fn a_caution_candidate_with_individual_review_is_deleted() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/dist/bundle.js", 2_000);
        let candidate =
            candidate_for(&fs, "root/dist/bundle.js", RiskLevel::ReviewRecommended).await;
        let mut reviewed = HashSet::new();
        reviewed.insert(candidate.id);

        let use_case = use_case(fs, Arc::new(InMemoryHistory::default()));
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate],
                reviewed_candidate_ids: reviewed,
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            entry.items[0].outcome,
            CleanupOutcome::MovedToTrash
        ));
    }

    #[tokio::test]
    async fn a_path_touching_the_hard_denylist_is_never_deleted_even_if_selected() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/.git/config", 100);
        let candidate = candidate_for(&fs, "root/.git/config", RiskLevel::Safe).await;

        let use_case = use_case(fs, Arc::new(InMemoryHistory::default()));
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            &entry.items[0].outcome,
            CleanupOutcome::Failed { .. }
        ));
    }

    #[tokio::test]
    async fn one_failing_candidate_does_not_affect_the_rest_of_the_batch() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/.git/config", 100);
        fs.insert_file("root/node_modules/pkg/index.js", 1_000);
        let denylisted = candidate_for(&fs, "root/.git/config", RiskLevel::Safe).await;
        let safe = candidate_for(&fs, "root/node_modules", RiskLevel::Safe).await;

        let use_case = use_case(fs, Arc::new(InMemoryHistory::default()));
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![denylisted, safe.clone()],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: None,
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            &entry.items[0].outcome,
            CleanupOutcome::Failed { .. }
        ));
        assert!(matches!(
            entry.items[1].outcome,
            CleanupOutcome::MovedToTrash
        ));
        assert_eq!(entry.total_reclaimed, safe.size);
    }

    /// Double de test dont la corbeille n'est jamais disponible (V3 Axe 4) — `move_to_trash`/
    /// `delete_permanently` paniquent si jamais appelés, pour prouver qu'un `MoveToTrash` explicite ne
    /// retombe jamais silencieusement sur l'un ou l'autre quand la corbeille est indisponible.
    struct UnavailableTrash;

    #[async_trait::async_trait]
    impl TrashPort for UnavailableTrash {
        fn is_available_for(&self, _path: &std::path::Path) -> bool {
            false
        }

        async fn move_to_trash(&self, _paths: &[PathBuf]) -> Result<TrashReceipt, DomainError> {
            panic!("move_to_trash must never be called when is_available_for is false");
        }

        async fn delete_permanently(&self, _paths: &[PathBuf]) -> Result<(), DomainError> {
            panic!("delete_permanently must never be called for an explicit MoveToTrash strategy");
        }
    }

    #[tokio::test]
    async fn an_explicit_permanent_delete_strategy_bypasses_the_trash_even_when_available() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/node_modules/pkg/index.js", 1_000);
        let candidate = candidate_for(&fs, "root/node_modules", RiskLevel::Safe).await;

        let use_case =
            ExecuteCleanupUseCase::new(fs.clone(), fs, Arc::new(InMemoryHistory::default()), false);
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: Some(DeletionStrategy::PermanentDelete),
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            entry.items[0].outcome,
            CleanupOutcome::DeletedPermanently
        ));
    }

    #[tokio::test]
    async fn an_explicit_move_to_trash_strategy_fails_cleanly_when_trash_is_unavailable() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("root/node_modules/pkg/index.js", 1_000);
        let candidate = candidate_for(&fs, "root/node_modules", RiskLevel::Safe).await;

        let use_case = ExecuteCleanupUseCase::new(
            fs,
            Arc::new(UnavailableTrash),
            Arc::new(InMemoryHistory::default()),
            false,
        );
        let entry = use_case
            .execute(CleanupRequest {
                session_id: ScanSessionId::new(),
                items: vec![candidate],
                reviewed_candidate_ids: HashSet::new(),
                deletion_strategy: Some(DeletionStrategy::MoveToTrash),
            })
            .await
            .expect("execute must succeed");

        assert!(matches!(
            &entry.items[0].outcome,
            CleanupOutcome::Failed { .. }
        ));
    }
}
