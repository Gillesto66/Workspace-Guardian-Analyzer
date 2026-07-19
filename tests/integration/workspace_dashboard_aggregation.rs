//! Jalon mesurable Phase 15 (docs/09-roadmap-v2.md, docs/adr/0013) : "Avec au moins 3 racines favorites
//! ayant chacune plusieurs sessions historisées, le tableau de bord affiche une tendance par racine
//! cohérente avec les données de `HistoryRepositoryPort::list`" et "une racine favorite sans historique
//! affiche un état vide explicite, jamais une erreur ni un `unwrap`." Utilise de vrais adaptateurs
//! (`JsonConfigRepository`, `JsonlHistoryRepository`) sur des fichiers temporaires réels — le "bout en
//! bout" que le jalon demande, pas seulement des doubles en mémoire (déjà couverts par les tests unitaires
//! de `WorkspaceDashboardUseCase`).
//!
//! `WorkspaceDashboardUseCase::new` ne prend ni `FileSystemPort` ni `TrashPort` — le jalon "aucune E/S au-
//! delà de l'historique et de la configuration" est donc vérifié par construction, pas seulement observé à
//! l'exécution : ce test ne pourrait même pas exprimer un appel de scan s'il le voulait.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use wg_application::use_cases::WorkspaceDashboardUseCase;
use wg_domain::entities::CandidateOrigin;
use wg_domain::ports::{
    CleanupHistoryEntry, CleanupHistoryItem, CleanupOutcome, ConfigRepositoryPort,
    HistoryRepositoryPort,
};
use wg_domain::value_objects::{FileSize, ScanSessionId};
use wg_infra_config::JsonConfigRepository;
use wg_infra_history::JsonlHistoryRepository;

fn entry(
    root: &str,
    file: &str,
    executed_at: &str,
    detected: u64,
    reclaimed: u64,
) -> CleanupHistoryEntry {
    CleanupHistoryEntry {
        id: Uuid::new_v4(),
        session_id: ScanSessionId::new(),
        executed_at: executed_at
            .parse::<DateTime<Utc>>()
            .expect("valid RFC3339 timestamp"),
        dry_run: false,
        items: vec![CleanupHistoryItem {
            path: PathBuf::from(root).join(file),
            size: FileSize::bytes(detected),
            origin: CandidateOrigin::RawSizeAggregate,
            outcome: CleanupOutcome::MovedToTrash,
        }],
        total_reclaimed: FileSize::bytes(reclaimed),
        disk_usage_before: FileSize::bytes(detected),
        disk_usage_after: None,
    }
}

#[tokio::test]
async fn three_favorite_roots_with_multiple_sessions_each_get_a_consistent_per_root_trend() {
    let config_dir = tempfile::tempdir().expect("config tempdir");
    let history_dir = tempfile::tempdir().expect("history tempdir");

    let config = JsonConfigRepository::new(config_dir.path().join("config.json"));
    let history = JsonlHistoryRepository::new(history_dir.path().join("history.jsonl"));

    let mut app_config = config.load().expect("load must succeed on a fresh config");
    app_config.favorites = vec![
        PathBuf::from("/workspace/alpha"),
        PathBuf::from("/workspace/beta"),
        PathBuf::from("/workspace/gamma"),
    ];
    config.save(&app_config).expect("save must succeed");

    // Alpha: 3 sessions, growing over time.
    history
        .record(&entry(
            "/workspace/alpha",
            "a1.bin",
            "2026-01-01T08:00:00Z",
            1_000,
            500,
        ))
        .unwrap();
    history
        .record(&entry(
            "/workspace/alpha",
            "a2.bin",
            "2026-01-02T08:00:00Z",
            2_000,
            1_500,
        ))
        .unwrap();
    history
        .record(&entry(
            "/workspace/alpha",
            "a3.bin",
            "2026-01-03T08:00:00Z",
            3_000,
            2_500,
        ))
        .unwrap();
    // Beta: a single session.
    history
        .record(&entry(
            "/workspace/beta",
            "b1.bin",
            "2026-01-01T09:00:00Z",
            10_000,
            9_000,
        ))
        .unwrap();
    // Gamma: no history at all — the explicit-empty-state case, seeded via favorites only.

    let use_case = WorkspaceDashboardUseCase::new(Arc::new(config), Arc::new(history));
    let summaries = use_case.execute().expect("execute must succeed");

    assert_eq!(
        summaries.len(),
        3,
        "one summary per favorite root, in favorites order"
    );

    let alpha = summaries
        .iter()
        .find(|s| s.root == Path::new("/workspace/alpha"))
        .unwrap();
    assert_eq!(
        alpha.trend.len(),
        3,
        "all 3 alpha sessions must appear in the trend"
    );
    assert_eq!(
        alpha.detected_bytes, 3_000,
        "headline numbers reflect the most recent session"
    );
    assert_eq!(alpha.reclaimed_bytes, 2_500);
    assert!(
        alpha.trend.windows(2).all(|pair| pair[0].at <= pair[1].at),
        "the trend must be chronologically ordered, oldest first"
    );

    let beta = summaries
        .iter()
        .find(|s| s.root == Path::new("/workspace/beta"))
        .unwrap();
    assert_eq!(beta.trend.len(), 1);
    assert_eq!(beta.reclaimed_bytes, 9_000);

    let gamma = summaries
        .iter()
        .find(|s| s.root == Path::new("/workspace/gamma"))
        .unwrap();
    assert!(
        gamma.trend.is_empty(),
        "a favorite root with no matching history must be an explicit empty state, never a panic"
    );
    assert_eq!(gamma.last_activity_at, None);
    assert_eq!(gamma.detected_bytes, 0);
    assert_eq!(gamma.reclaimed_bytes, 0);
}

#[tokio::test]
async fn no_favorites_and_no_history_at_all_is_an_empty_list_not_an_error() {
    let config_dir = tempfile::tempdir().expect("config tempdir");
    let history_dir = tempfile::tempdir().expect("history tempdir");

    let config = JsonConfigRepository::new(config_dir.path().join("config.json"));
    let history = JsonlHistoryRepository::new(history_dir.path().join("history.jsonl"));

    let use_case = WorkspaceDashboardUseCase::new(Arc::new(config), Arc::new(history));
    let summaries = use_case
        .execute()
        .expect("execute must succeed even on a completely fresh installation");

    assert!(summaries.is_empty());
}
