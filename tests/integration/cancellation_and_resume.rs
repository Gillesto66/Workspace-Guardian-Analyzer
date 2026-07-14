//! Jalon Phase 1 (docs/06-roadmap.md) : "Annulation d'un scan en cours produit l'événement `Cancelled`
//! en moins de 200 ms [...] et ce comportement est identique (même test, même seuil) qu'il tourne contre
//! `RealFileSystem` ou `InMemoryFileSystem`."
//!
//! Jalon Phase 7 (docs/06-roadmap.md ; docs/01-risques-cas-limites.md §7 ; docs/adr/0008) : "Une
//! interruption forcée (kill du process) suivie d'un redémarrage et d'une reprise ne recompte ni n'omet
//! aucun sous-arbre déjà marqué complet". Couvert par les tests `a_forced_interruption_then_resume_*`
//! ci-dessous — un scan interrompu en cours de route, dont seul l'état persisté sur disque (un vrai
//! `JsonCheckpointRepository` adossé à un `tempdir`) survit, simulant un redémarrage de process complet
//! (nouveau `ScanWorkspaceUseCase`, nouvel arbre source, nouvel agrégateur).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use wg_application::use_cases::ScanWorkspaceUseCase;
use wg_domain::entities::{ScanCheckpoint, ScanOptions};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{
    FileSystemPort, RulesRepositoryPort, ScanCheckpointRepositoryPort, ScanEventSink,
};
use wg_domain::rules::RuleSet;
use wg_domain::{CancellationToken, DomainError};
use wg_infra_checkpoint::JsonCheckpointRepository;
use wg_infra_fs::RealFileSystem;
use wg_testkit::fixture_presets;
use wg_testkit::in_memory_fs::InMemoryFileSystem;
use wg_testkit::synthetic_tree::build_in_memory;

const CANCELLATION_BUDGET: Duration = Duration::from_millis(200);

struct CancelledFlagSink(Arc<AtomicBool>);

#[async_trait]
impl ScanEventSink for CancelledFlagSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        if matches!(event, ScanEvent::Cancelled { .. }) {
            self.0.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
}

#[tokio::test]
async fn cancellation_is_perceived_under_200ms_on_real_file_system() {
    let temp = tempfile::tempdir().expect("tempdir");
    for i in 0..5000 {
        std::fs::write(temp.path().join(format!("file_{i:05}.txt")), b"x").unwrap();
    }

    let cancellation = CancellationToken::new();
    let cancelled_seen = Arc::new(AtomicBool::new(false));
    let sink = Arc::new(CancelledFlagSink(cancelled_seen.clone()));

    let fs = RealFileSystem::new();
    let root = temp.path().to_path_buf();
    let cancellation_for_scan = cancellation.clone();

    let started = Instant::now();
    let scan_handle = tokio::spawn(async move {
        fs.scan(
            &[root],
            &wg_domain::rules::RuleSet::default(),
            &ScanOptions::default(),
            cancellation_for_scan,
            sink,
        )
        .await
    });

    cancellation.cancel();
    scan_handle.await.unwrap().unwrap();
    let elapsed = started.elapsed();

    assert!(
        cancelled_seen.load(Ordering::SeqCst),
        "the Cancelled event must have been observed"
    );
    assert!(
        elapsed < CANCELLATION_BUDGET,
        "cancellation took {elapsed:?}, expected < {CANCELLATION_BUDGET:?}"
    );
}

#[tokio::test]
async fn cancellation_is_perceived_under_200ms_on_in_memory_file_system() {
    let preset = fixture_presets::MEDIUM;
    let spec = preset.spec("root");
    let fs = build_in_memory(&spec);

    let cancellation = CancellationToken::new();
    let cancelled_seen = Arc::new(AtomicBool::new(false));
    let sink = Arc::new(CancelledFlagSink(cancelled_seen.clone()));

    let root = PathBuf::from("root");
    let cancellation_for_scan = cancellation.clone();

    let started = Instant::now();
    let scan_handle = tokio::spawn(async move {
        fs.scan(
            &[root],
            &wg_domain::rules::RuleSet::default(),
            &ScanOptions::default(),
            cancellation_for_scan,
            sink,
        )
        .await
    });

    cancellation.cancel();
    scan_handle.await.unwrap().unwrap();
    let elapsed = started.elapsed();

    assert!(
        cancelled_seen.load(Ordering::SeqCst),
        "the Cancelled event must have been observed"
    );
    assert!(
        elapsed < CANCELLATION_BUDGET,
        "cancellation took {elapsed:?}, expected < {CANCELLATION_BUDGET:?}"
    );
}

struct BundledOnlyRules;

impl RulesRepositoryPort for BundledOnlyRules {
    fn load_rule_set(&self) -> Result<RuleSet, DomainError> {
        Ok(RuleSet::default())
    }

    fn reload(&self) -> Result<RuleSet, DomainError> {
        Ok(RuleSet::default())
    }
}

/// Petit arbre déterministe à buckets multiples et de taille égale — contrairement aux presets nommés
/// (`small`/`medium`/`large`/`xlarge`), qui ne paramètrent que le nombre total d'entrées/la profondeur,
/// pas la forme des buckets de premier niveau.
fn build_multi_bucket_tree(bucket_count: usize, files_per_bucket: usize) -> InMemoryFileSystem {
    let fs = InMemoryFileSystem::new();
    for bucket in 0..bucket_count {
        for file in 0..files_per_bucket {
            fs.insert_file(format!("root/bucket_{bucket}/file_{file}.bin"), 1024);
        }
    }
    fs
}

/// Force le scan à s'arrêter dès que le premier `ScanEvent::Checkpoint` est observé — simule un kill de
/// process survenant juste après qu'un sous-arbre a été marqué complet.
struct CancelOnFirstCheckpointSink {
    cancellation: CancellationToken,
    checkpoints: Arc<StdMutex<Vec<ScanCheckpoint>>>,
}

#[async_trait]
impl ScanEventSink for CancelOnFirstCheckpointSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        if let ScanEvent::Checkpoint(checkpoint) = event {
            self.checkpoints.lock().unwrap().push(checkpoint);
            self.cancellation.cancel();
        }
        Ok(())
    }
}

struct CheckpointCollectingSink(Arc<StdMutex<Vec<ScanCheckpoint>>>);

#[async_trait]
impl ScanEventSink for CheckpointCollectingSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        if let ScanEvent::Checkpoint(checkpoint) = event {
            self.0.lock().unwrap().push(checkpoint);
        }
        Ok(())
    }
}

/// Cœur du jalon Phase 7 (docs/adr/0008) : lance un scan de référence complet, puis un scan interrompu
/// (annulation forcée dès le premier checkpoint observé ; seul l'état persisté sur `checkpoint_repository`
/// survit — le reste, y compris l'arbre source et l'agrégateur, est reconstruit à neuf pour la reprise,
/// simulant fidèlement un redémarrage de process), puis une reprise. Vérifie qu'aucun sous-arbre de
/// premier niveau n'est jamais ni omis ni recompté à travers les deux tentatives combinées — vérification
/// robuste au moment exact où l'interruption survient (que la course annulation/traitement du bucket
/// suivant soit gagnée tôt ou tard, l'ensemble des sous-arbres jamais rejoués deux fois reste garanti par
/// construction, voir docs/adr/0008).
async fn assert_resume_never_omits_nor_recounts_a_bucket(
    reference_fs: Arc<dyn FileSystemPort>,
    interrupted_fs: Arc<dyn FileSystemPort>,
    resumed_fs: Arc<dyn FileSystemPort>,
    roots: Vec<PathBuf>,
) {
    let reference_use_case = ScanWorkspaceUseCase::new(reference_fs, Arc::new(BundledOnlyRules));
    let reference_outcome = reference_use_case
        .execute(
            roots.clone(),
            ScanOptions {
                enable_checkpointing: true,
                ..ScanOptions::default()
            },
            CancellationToken::new(),
        )
        .await
        .expect("the uninterrupted reference scan must succeed");

    let checkpoints_dir = tempfile::tempdir().expect("tempdir for the checkpoint repository");
    let checkpoint_repository: Arc<dyn ScanCheckpointRepositoryPort> = Arc::new(
        JsonCheckpointRepository::new(checkpoints_dir.path().to_path_buf()),
    );

    let interrupted_use_case =
        ScanWorkspaceUseCase::new(interrupted_fs, Arc::new(BundledOnlyRules))
            .with_checkpoint_repository(checkpoint_repository.clone());
    let cancellation = CancellationToken::new();
    let checkpoints_before_crash = Arc::new(StdMutex::new(Vec::new()));
    let cancelling_sink: Arc<dyn ScanEventSink> = Arc::new(CancelOnFirstCheckpointSink {
        cancellation: cancellation.clone(),
        checkpoints: checkpoints_before_crash.clone(),
    });

    interrupted_use_case
        .execute_with_progress(
            roots.clone(),
            ScanOptions {
                enable_checkpointing: true,
                ..ScanOptions::default()
            },
            cancellation,
            Some(cancelling_sink),
        )
        .await
        .expect("an interrupted (cancelled) scan call must not itself error out");

    let checkpoints_before_crash = checkpoints_before_crash.lock().unwrap().clone();
    assert!(
        !checkpoints_before_crash.is_empty(),
        "at least one checkpoint must have been persisted before the simulated crash"
    );

    // "Redémarrage" : un `ScanWorkspaceUseCase` entièrement neuf, un nouvel arbre source (même contenu),
    // rien ne survit hormis ce que `checkpoint_repository` a persisté sur "disque".
    let resumed_use_case = ScanWorkspaceUseCase::new(resumed_fs, Arc::new(BundledOnlyRules))
        .with_checkpoint_repository(checkpoint_repository);
    let checkpoints_after_resume = Arc::new(StdMutex::new(Vec::new()));
    let collecting_sink: Arc<dyn ScanEventSink> =
        Arc::new(CheckpointCollectingSink(checkpoints_after_resume.clone()));

    resumed_use_case
        .execute_with_progress(
            roots,
            ScanOptions {
                resume: true,
                ..ScanOptions::default()
            },
            CancellationToken::new(),
            Some(collecting_sink),
        )
        .await
        .expect("the resumed scan must succeed");

    let mut all_completed_subpaths: Vec<PathBuf> = checkpoints_before_crash
        .iter()
        .flat_map(|checkpoint| checkpoint.completed_subpaths.clone())
        .collect();
    all_completed_subpaths.extend(
        checkpoints_after_resume
            .lock()
            .unwrap()
            .iter()
            .flat_map(|checkpoint| checkpoint.completed_subpaths.clone()),
    );

    let unique: HashSet<&PathBuf> = all_completed_subpaths.iter().collect();
    assert_eq!(
        unique.len(),
        all_completed_subpaths.len(),
        "no top-level bucket must ever be checkpointed twice across the interrupted + resumed attempts"
    );

    let reference_bucket_count = reference_outcome.session.checkpoints.len();
    assert_eq!(
        unique.len(),
        reference_bucket_count,
        "every top-level bucket checkpointed by the reference run must be checkpointed exactly once \
         across the interrupted + resumed attempts combined"
    );
}

#[tokio::test]
async fn a_forced_interruption_then_resume_neither_recounts_nor_omits_any_bucket() {
    const BUCKETS: usize = 6;
    const FILES_PER_BUCKET: usize = 4;
    // Latence artificielle sur la tentative interrompue uniquement : laisse au consommateur d'événements
    // (qui annule dès le premier checkpoint) le temps d'être réellement ordonnancé avant que le scan,
    // minuscule, ne fonce jusqu'au bout en une seule fois (docs/07-tests-acceptation.md §4.2 : usage prévu
    // de la latence injectable, ici pour la robustesse du test plutôt que pour mesurer un débit réseau).
    let interrupted_fs: Arc<dyn FileSystemPort> = Arc::new(
        build_multi_bucket_tree(BUCKETS, FILES_PER_BUCKET).with_latency(Duration::from_millis(5)),
    );

    assert_resume_never_omits_nor_recounts_a_bucket(
        Arc::new(build_multi_bucket_tree(BUCKETS, FILES_PER_BUCKET)),
        interrupted_fs,
        Arc::new(build_multi_bucket_tree(BUCKETS, FILES_PER_BUCKET)),
        vec![PathBuf::from("root")],
    )
    .await;
}

/// Variante à grande échelle du jalon Phase 7 ("y compris sur le preset xlarge") — volontairement
/// `#[ignore]` : trois scans complets d'un arbre à 10 millions d'entrées (référence + interrompu + repris)
/// sont trop lents pour tourner à chaque `cargo test --workspace`. Exécutée uniquement en nightly CI
/// (`cargo test --workspace -- --ignored`), voir `.github/workflows/bench.yml`.
#[tokio::test]
#[ignore = "coûteux (preset xlarge, 10M entrées) — exécuté uniquement en nightly CI, voir bench.yml"]
async fn a_forced_interruption_then_resume_neither_recounts_nor_omits_any_bucket_on_xlarge() {
    let spec = fixture_presets::XLARGE.spec("root");
    let interrupted_fs: Arc<dyn FileSystemPort> =
        Arc::new(build_in_memory(&spec).with_latency(Duration::from_micros(50)));

    assert_resume_never_omits_nor_recounts_a_bucket(
        Arc::new(build_in_memory(&spec)),
        interrupted_fs,
        Arc::new(build_in_memory(&spec)),
        vec![spec.root.clone()],
    )
    .await;
}
