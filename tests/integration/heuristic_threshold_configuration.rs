//! Jalon Phase 3 (docs/06-roadmap.md) : "Modifier un seuil (ex. `large_binary_min_size`) via
//! configuration change le résultat sans recompilation." Le seuil est changé en déposant un
//! `heuristics.yaml` dans un répertoire de règles utilisateur (docs/05-moteur-regles.md §6) — aucun code
//! Rust n'est touché entre les deux scans de ce test.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use wg_domain::entities::{CandidateOrigin, ScanOptions};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, RulesRepositoryPort, ScanEventSink};
use wg_domain::{CancellationToken, DomainError};
use wg_infra_fs::RealFileSystem;
use wg_infra_rules::YamlRulesRepository;

struct CollectingSink(Mutex<Vec<ScanEvent>>);

#[async_trait]
impl ScanEventSink for CollectingSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

async fn is_flagged_as_large_binary(
    root: &std::path::Path,
    repository: &YamlRulesRepository,
) -> bool {
    let rule_set = repository.load_rule_set().expect("rule set must load");
    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

    RealFileSystem::new()
        .scan(
            &[root.to_path_buf()],
            &rule_set,
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .expect("scan must succeed");

    let flagged = sink.0.lock().unwrap().iter().any(|event| {
        matches!(
            event,
            ScanEvent::CandidateFound(candidate)
                if matches!(&candidate.origin, CandidateOrigin::Heuristic { detector_id, .. } if detector_id == "large_binary")
        )
    });
    flagged
}

#[tokio::test]
async fn changing_the_large_binary_threshold_via_user_config_changes_the_result() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    // 2 Mo : très en dessous du défaut bundled (200 Mo), pour ne jamais être flaggé sans override.
    std::fs::write(
        workspace.path().join("medium.bin"),
        vec![0u8; 2 * 1024 * 1024],
    )
    .unwrap();

    let bundled_only = YamlRulesRepository::bundled_only();
    assert!(
        !is_flagged_as_large_binary(workspace.path(), &bundled_only).await,
        "a 2 MB file must not be flagged as large_binary under the default 200 MB threshold"
    );

    let user_rules_dir = tempfile::tempdir().expect("user rules tempdir");
    std::fs::write(
        user_rules_dir.path().join("heuristics.yaml"),
        "large_binary:\n  min_size_mb: 1\n",
    )
    .unwrap();
    let with_override = YamlRulesRepository::new(Some(user_rules_dir.path().to_path_buf()));

    assert!(
        is_flagged_as_large_binary(workspace.path(), &with_override).await,
        "lowering large_binary_min_size to 1 MB via user config must flag the same 2 MB file, \
         with no recompilation involved"
    );
}

#[tokio::test]
async fn reload_picks_up_a_config_change_made_between_two_calls() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    std::fs::write(
        workspace.path().join("medium.bin"),
        vec![0u8; 2 * 1024 * 1024],
    )
    .unwrap();

    let user_rules_dir = tempfile::tempdir().expect("user rules tempdir");
    let repository = YamlRulesRepository::new(Some(user_rules_dir.path().to_path_buf()));

    assert!(!is_flagged_as_large_binary(workspace.path(), &repository).await);

    // Simule un utilisateur éditant sa configuration entre deux scans, sans redémarrer l'application
    // (docs/05-moteur-regles.md §6 : rechargement à chaud).
    std::fs::write(
        user_rules_dir.path().join("heuristics.yaml"),
        "large_binary:\n  min_size_mb: 1\n",
    )
    .unwrap();
    repository.reload().expect("reload must succeed");

    assert!(is_flagged_as_large_binary(workspace.path(), &repository).await);
}
