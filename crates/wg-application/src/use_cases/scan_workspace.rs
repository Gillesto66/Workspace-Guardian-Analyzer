//! Use Case du scan MVP (Phase 1, docs/06-roadmap.md). Orchestre `FileSystemPort::scan` et agrège le
//! flux de `ScanEvent` via `ScanAggregator` (domaine, pur) — cette couche ne connaît aucun détail
//! concret d'I/O, uniquement les ports de `wg-domain`.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use wg_domain::entities::{CleanupCandidate, ScanOptions, ScanSession, ScanStatus};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{
    FileSystemPort, RulesRepositoryPort, ScanCheckpointRepositoryPort, ScanCheckpointState,
    ScanEventSink, VersionControlPort,
};
use wg_domain::services::ScanAggregator;
use wg_domain::value_objects::ScanSessionId;
use wg_domain::{CancellationToken, DomainError};

use super::version_control_guard::raise_tracked_candidates;
use crate::errors::ApplicationResult;

/// Nombre maximal de candidats conservés (docs/04-modele-donnees.md §1) — borne la mémoire indépendamment
/// du nombre total de fichiers scannés (quelques Mo au plafond). Un dépassement est toujours signalé par
/// [`ScanOutcome::omitted_candidates`], jamais silencieux.
const MAX_RETAINED_CANDIDATES: usize = 10_000;

/// Résultat borné d'un scan : jamais l'arbre complet, seulement des agrégats. `session` porte les
/// statistiques et les métadonnées nécessaires à la génération de rapport (Phase 4) et à la persistance
/// d'historique — pas de duplication de `ScanStats` en dehors de `session.stats`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOutcome {
    pub session: ScanSession,
    pub top_candidates: Vec<CleanupCandidate>,
    /// Candidats trouvés mais écartés par le plafond de rétention.
    #[serde(default)]
    pub omitted_candidates: u64,
}

pub struct ScanWorkspaceUseCase {
    file_system: Arc<dyn FileSystemPort>,
    rules_repository: Arc<dyn RulesRepositoryPort>,
    checkpoint_repository: Option<Arc<dyn ScanCheckpointRepositoryPort>>,
    version_control: Option<Arc<dyn VersionControlPort>>,
}

impl ScanWorkspaceUseCase {
    pub fn new(
        file_system: Arc<dyn FileSystemPort>,
        rules_repository: Arc<dyn RulesRepositoryPort>,
    ) -> Self {
        Self {
            file_system,
            rules_repository,
            checkpoint_repository: None,
            version_control: None,
        }
    }

    /// Additif (Phase 7, docs/01-risques-cas-limites.md §7) : active la persistance des points de reprise.
    /// Sans cet appel, `ScanOptions.resume` reste sans effet — comportement inchangé pour tout appelant
    /// existant qui ne l'utilise pas.
    pub fn with_checkpoint_repository(
        mut self,
        checkpoint_repository: Arc<dyn ScanCheckpointRepositoryPort>,
    ) -> Self {
        self.checkpoint_repository = Some(checkpoint_repository);
        self
    }

    /// Additif (docs/adr/0019) : sans cet appel, le suivi Git n'est pas vérifié.
    pub fn with_version_control(mut self, version_control: Arc<dyn VersionControlPort>) -> Self {
        self.version_control = Some(version_control);
        self
    }

    pub async fn execute(
        &self,
        roots: Vec<PathBuf>,
        options: ScanOptions,
        cancellation: CancellationToken,
    ) -> ApplicationResult<ScanOutcome> {
        self.execute_with_progress(roots, options, cancellation, None)
            .await
    }

    /// Identique à [`Self::execute`], avec un puits d'événements optionnel recevant une copie de chaque
    /// `ScanEvent` au fil de l'eau (Phase 5, docs/02-architecture.md §6) — utilisé par le pont d'événements
    /// Tauri pour relayer la progression en direct sans dupliquer la logique d'agrégation. Une défaillance
    /// de ce puits externe (ex. fenêtre fermée pendant le scan) n'interrompt jamais le scan lui-même :
    /// seul le puits interne (`ChannelEventSink`) est critique au pipeline.
    pub async fn execute_with_progress(
        &self,
        roots: Vec<PathBuf>,
        mut options: ScanOptions,
        cancellation: CancellationToken,
        progress_sink: Option<Arc<dyn ScanEventSink>>,
    ) -> ApplicationResult<ScanOutcome> {
        let started_at = Utc::now();
        let session_roots = roots.clone();

        if options.resume {
            self.resolve_resume_plan(&roots, &mut options).await;
        }
        let session_options = options.clone();

        // Rechargé à chaque scan (Phase 2, docs/05-moteur-regles.md §6) : une modification des règles
        // utilisateur depuis le dernier scan est prise en compte sans redémarrer l'application.
        let rules_repository = self.rules_repository.clone();
        let rule_set =
            tokio::task::spawn_blocking(move || rules_repository.load_rule_set()).await??;

        let (tx, mut rx) = mpsc::channel::<ScanEvent>(256);
        let sink: Arc<dyn ScanEventSink> = Arc::new(ChannelEventSink(tx));

        let file_system = self.file_system.clone();
        let scan_cancellation = cancellation.clone();
        let scan_handle = tokio::spawn(async move {
            file_system
                .scan(&roots, &rule_set, &options, scan_cancellation, sink)
                .await
        });

        let mut aggregator = ScanAggregator::new(MAX_RETAINED_CANDIDATES);
        // `FileSystemPort::scan` génère lui-même le `ScanSessionId` transporté par `ScanEvent::Started`
        // (seul point du pipeline qui le connaît avant la fin du scan) : on le réutilise tel quel pour la
        // session finale plutôt que d'en générer un second, pour qu'un identifiant de session unique
        // corrèle le flux de progression et le résultat final (rapport, historique).
        let mut session_id = None;
        while let Some(event) = rx.recv().await {
            if let ScanEvent::Started { session_id: id, .. } = &event {
                session_id = Some(*id);
            }
            if let Some(progress_sink) = &progress_sink {
                if let Err(error) = progress_sink.send(event.clone()).await {
                    tracing::warn!(%error, "puits de progression externe indisponible, scan poursuivi");
                }
            }
            let is_checkpoint = matches!(event, ScanEvent::Checkpoint(_));
            aggregator.apply(&event);

            // Persisté dès l'observation (pas en fin de scan) : une panne forcée ne doit jamais perdre un
            // point de reprise déjà annoncé par le moteur (docs/01-risques-cas-limites.md §7).
            if is_checkpoint {
                self.persist_checkpoint(&session_roots, &aggregator).await;
            }
        }

        scan_handle.await??;

        let status = if cancellation.is_cancelled() {
            ScanStatus::Cancelled
        } else {
            ScanStatus::Completed
        };

        // Un scan intégralement terminé n'a plus rien à reprendre — l'état de reprise deviendrait
        // trompeur (il pointerait vers une session révolue) s'il survivait au-delà de ce point.
        if status == ScanStatus::Completed {
            self.clear_checkpoint(&session_roots).await;
        }

        let mut stats = aggregator.stats().clone();
        let checkpoints = aggregator.checkpoints().to_vec();
        let omitted_candidates = aggregator.omitted_candidates();
        let mut top_candidates = aggregator.into_top_candidates();
        if let Some(version_control) = &self.version_control {
            let tracked = raise_tracked_candidates(version_control, &mut top_candidates).await;
            stats.reclaimable_bytes = stats.reclaimable_bytes.saturating_sub(tracked);
        }

        let session = ScanSession {
            id: session_id.unwrap_or_else(ScanSessionId::new),
            roots: session_roots,
            started_at,
            finished_at: Some(Utc::now()),
            status,
            stats,
            checkpoints,
            options: session_options,
        };

        Ok(ScanOutcome {
            session,
            top_candidates,
            omitted_candidates,
        })
    }

    /// Charge un éventuel état de reprise pour ces racines et peuple `options` en conséquence. Toute
    /// défaillance (lecture, désérialisation, tâche interrompue) dégrade silencieusement vers "aucune
    /// reprise disponible" plutôt que de faire échouer le scan — même convention de résilience que les
    /// autres ports de persistance locale (config, historique) : un état de reprise est une optimisation,
    /// jamais une condition de fonctionnement.
    async fn resolve_resume_plan(&self, roots: &[PathBuf], options: &mut ScanOptions) {
        let Some(checkpoint_repository) = self.checkpoint_repository.clone() else {
            tracing::warn!(
                "reprise demandée sans ScanCheckpointRepositoryPort configuré, scan repris depuis zéro"
            );
            return;
        };

        options.enable_checkpointing = true;

        let roots_for_lookup = roots.to_vec();
        let prior_state = tokio::task::spawn_blocking(move || {
            checkpoint_repository.find_for_roots(&roots_for_lookup)
        })
        .await;

        match prior_state {
            Ok(Ok(Some(state))) => {
                options.resume_completed_subpaths = state
                    .checkpoints
                    .iter()
                    .flat_map(|checkpoint| checkpoint.completed_subpaths.clone())
                    .collect();
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                tracing::warn!(%error, "lecture du point de reprise impossible, scan repris depuis zéro");
            }
            Err(error) => {
                tracing::warn!(
                    %error,
                    "tâche de lecture du point de reprise interrompue, scan repris depuis zéro"
                );
            }
        }
    }

    /// Persiste l'état de reprise courant dès qu'un `ScanEvent::Checkpoint` est observé — jamais en fin de
    /// scan uniquement, puisqu'une panne forcée doit pouvoir survenir à tout moment sans rien perdre de ce
    /// qui a déjà été annoncé comme achevé par le moteur. Best-effort : ne fait jamais échouer le scan.
    async fn persist_checkpoint(&self, roots: &[PathBuf], aggregator: &ScanAggregator) {
        let Some(checkpoint_repository) = self.checkpoint_repository.clone() else {
            return;
        };

        let state = ScanCheckpointState {
            roots: roots.to_vec(),
            checkpoints: aggregator.checkpoints().to_vec(),
            saved_at: Utc::now(),
        };

        match tokio::task::spawn_blocking(move || checkpoint_repository.save(&state)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::warn!(%error, "échec de persistance du point de reprise, scan poursuivi");
            }
            Err(error) => {
                tracing::warn!(
                    %error,
                    "tâche de persistance du point de reprise interrompue, scan poursuivi"
                );
            }
        }
    }

    /// Un scan `Completed` n'a plus besoin de son état de reprise : le supprimer évite qu'une future
    /// tentative sur les mêmes racines ne saute à tort des sous-arbres d'une session révolue.
    async fn clear_checkpoint(&self, roots: &[PathBuf]) {
        let Some(checkpoint_repository) = self.checkpoint_repository.clone() else {
            return;
        };

        let roots = roots.to_vec();
        match tokio::task::spawn_blocking(move || checkpoint_repository.clear(&roots)).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::warn!(%error, "échec du nettoyage du point de reprise après un scan complet");
            }
            Err(error) => {
                tracing::warn!(
                    %error,
                    "tâche de nettoyage du point de reprise interrompue après un scan complet"
                );
            }
        }
    }
}

/// Pont entre le canal Tokio (infrastructure) et le port `ScanEventSink` (domaine) — le domaine ne sait
/// pas qu'un `tokio::sync::mpsc` existe derrière ce trait.
struct ChannelEventSink(mpsc::Sender<ScanEvent>);

#[async_trait]
impl ScanEventSink for ChannelEventSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        self.0
            .send(event)
            .await
            .map_err(|_| DomainError::Unexpected("canal d'événements de scan fermé".into()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use wg_domain::rules::RuleSet;
    use wg_testkit::in_memory_fs::InMemoryFileSystem;

    use super::*;

    struct BundledOnlyRules;

    impl RulesRepositoryPort for BundledOnlyRules {
        fn load_rule_set(&self) -> Result<RuleSet, DomainError> {
            Ok(RuleSet::default())
        }

        fn reload(&self) -> Result<RuleSet, DomainError> {
            Ok(RuleSet::default())
        }
    }

    #[derive(Default)]
    struct CollectingSink(StdMutex<Vec<ScanEvent>>);

    #[async_trait]
    impl ScanEventSink for CollectingSink {
        async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
            self.0.lock().unwrap().push(event);
            Ok(())
        }
    }

    #[tokio::test]
    async fn the_final_session_id_matches_the_id_carried_by_the_started_event() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/readme.md", 10);
        let file_system: Arc<dyn FileSystemPort> = Arc::new(fs);
        let use_case = ScanWorkspaceUseCase::new(file_system, Arc::new(BundledOnlyRules));

        let progress = Arc::new(CollectingSink::default());
        let outcome = use_case
            .execute_with_progress(
                vec![PathBuf::from("root")],
                ScanOptions::default(),
                CancellationToken::new(),
                Some(progress.clone() as Arc<dyn ScanEventSink>),
            )
            .await
            .expect("execute_with_progress must succeed");

        let started_session_id = progress
            .0
            .lock()
            .unwrap()
            .iter()
            .find_map(|event| match event {
                ScanEvent::Started { session_id, .. } => Some(*session_id),
                _ => None,
            })
            .expect("a Started event must have been forwarded");

        assert_eq!(outcome.session.id, started_session_id);
    }

    #[tokio::test]
    async fn execute_without_a_progress_sink_behaves_like_before() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/readme.md", 10);
        let file_system: Arc<dyn FileSystemPort> = Arc::new(fs);
        let use_case = ScanWorkspaceUseCase::new(file_system, Arc::new(BundledOnlyRules));

        let outcome = use_case
            .execute(
                vec![PathBuf::from("root")],
                ScanOptions::default(),
                CancellationToken::new(),
            )
            .await
            .expect("execute must succeed");

        assert_eq!(outcome.session.stats.files_scanned, 1);
    }
}
