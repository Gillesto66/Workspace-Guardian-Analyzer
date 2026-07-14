//! Jalon Phase 1 / docs/07-tests-acceptation.md §3 : "Un lien symbolique pointant vers un ancêtre ne
//! provoque ni boucle infinie ni crash ; le scan se termine dans un temps borné."
//!
//! La création de liens symboliques nécessite des privilèges élevés ou le "Mode développeur" sur
//! Windows ; si l'environnement d'exécution ne le permet pas, le test s'auto-ignore plutôt que
//! d'échouer pour une raison indépendante du code testé.

use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use wg_domain::entities::ScanOptions;
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, ScanEventSink};
use wg_domain::{CancellationToken, DomainError};
use wg_infra_fs::RealFileSystem;

const SCAN_TIMEOUT: Duration = Duration::from_secs(10);

struct CollectingSink(Mutex<Vec<ScanEvent>>);

#[async_trait]
impl ScanEventSink for CollectingSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

fn try_create_self_referential_symlink(dir: &Path, link_path: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir, link_path).is_ok()
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(dir, link_path).is_ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (dir, link_path);
        false
    }
}

#[tokio::test]
async fn a_symlink_loop_terminates_within_a_bounded_time() {
    let temp = tempfile::tempdir().expect("tempdir");
    let dir_a = temp.path().join("a");
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::write(dir_a.join("file.txt"), b"x").unwrap();

    let link_path = dir_a.join("loop_back_to_a");
    if !try_create_self_referential_symlink(&dir_a, &link_path) {
        eprintln!(
            "symlink_cycle: impossible de créer un lien symbolique dans cet environnement \
             (privilèges/Mode développeur requis sur Windows) — test ignoré."
        );
        return;
    }

    let fs = RealFileSystem::new();
    let options = ScanOptions {
        follow_symlinks: true,
        ..ScanOptions::default()
    };
    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

    let result = tokio::time::timeout(
        SCAN_TIMEOUT,
        fs.scan(
            &[temp.path().to_path_buf()],
            &wg_domain::rules::RuleSet::default(),
            &options,
            CancellationToken::new(),
            sink.clone(),
        ),
    )
    .await;

    assert!(
        result.is_ok(),
        "scan must terminate within {SCAN_TIMEOUT:?}, not hang on a symlink loop"
    );
    result
        .unwrap()
        .expect("scan must not fail/crash on a symlink loop");

    let events = sink.0.lock().unwrap();
    let completed = events
        .iter()
        .any(|event| matches!(event, ScanEvent::Completed(_)));
    assert!(
        completed,
        "the scan should still reach completion despite the symlink loop"
    );
}
