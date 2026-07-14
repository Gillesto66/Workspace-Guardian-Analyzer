//! Jalon Phase 1 (docs/06-roadmap.md) : la même suite de tests d'intégration du moteur de scan est
//! exécutée une fois contre `RealFileSystem` (sur disque temporaire réel) et une fois contre
//! `InMemoryFileSystem` — preuve concrète de la substituabilité de Liskov entre adaptateurs, pas
//! seulement une affirmation dans la documentation (ADR 0005).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use wg_domain::entities::{ScanOptions, ScanStats};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, ScanEventSink};
use wg_domain::{CancellationToken, DomainError};
use wg_infra_fs::RealFileSystem;
use wg_testkit::in_memory_fs::InMemoryFileSystem;

struct FinalStatsSink(Arc<std::sync::Mutex<Option<ScanStats>>>);

#[async_trait]
impl ScanEventSink for FinalStatsSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        if let ScanEvent::Completed(stats) = event {
            *self.0.lock().unwrap() = Some(stats);
        }
        Ok(())
    }
}

async fn scan_and_collect_stats(fs: &dyn FileSystemPort, root: PathBuf) -> ScanStats {
    let holder = Arc::new(std::sync::Mutex::new(None));
    fs.scan(
        &[root],
        &wg_domain::rules::RuleSet::default(),
        &ScanOptions::default(),
        CancellationToken::new(),
        Arc::new(FinalStatsSink(holder.clone())),
    )
    .await
    .expect("scan should succeed");

    let stats = holder.lock().unwrap().clone();
    stats.expect("scan should have completed")
}

/// Construit exactement la même arborescence logique sur les deux adaptateurs : un projet Node.js
/// minimal avec un `node_modules` volumineux et un fichier source isolé à la racine.
fn build_reference_tree_on_disk(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
    std::fs::write(root.join("node_modules/pkg/index.js"), vec![0u8; 1000]).unwrap();
    std::fs::write(root.join("node_modules/pkg/package.json"), vec![0u8; 200]).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.rs"), vec![0u8; 50]).unwrap();
    std::fs::write(root.join("package.json"), vec![0u8; 30]).unwrap();
}

fn build_reference_tree_in_memory(fs: &InMemoryFileSystem, root: &std::path::Path) {
    fs.insert_file(root.join("node_modules/pkg/index.js"), 1000);
    fs.insert_file(root.join("node_modules/pkg/package.json"), 200);
    fs.insert_file(root.join("src/main.rs"), 50);
    fs.insert_file(root.join("package.json"), 30);
}

#[tokio::test]
async fn real_and_in_memory_filesystems_agree_on_scan_stats() {
    let temp = tempfile::tempdir().expect("tempdir");
    build_reference_tree_on_disk(temp.path());

    let real_stats =
        scan_and_collect_stats(&RealFileSystem::new(), temp.path().to_path_buf()).await;

    let in_memory_root = PathBuf::from("workspace_root");
    let in_memory_fs = InMemoryFileSystem::new();
    build_reference_tree_in_memory(&in_memory_fs, &in_memory_root);
    let in_memory_stats = scan_and_collect_stats(&in_memory_fs, in_memory_root).await;

    assert_eq!(real_stats.files_scanned, in_memory_stats.files_scanned);
    assert_eq!(
        real_stats.directories_scanned,
        in_memory_stats.directories_scanned
    );
    assert_eq!(real_stats.bytes_scanned, in_memory_stats.bytes_scanned);
    assert_eq!(
        real_stats.candidates_found,
        in_memory_stats.candidates_found
    );
    assert_eq!(
        real_stats.reclaimable_bytes,
        in_memory_stats.reclaimable_bytes
    );
}

#[tokio::test]
async fn both_adapters_report_the_same_top_level_candidate_count() {
    let counting = Arc::new(AtomicU64::new(0));

    struct CandidateCountSink(Arc<AtomicU64>);
    #[async_trait]
    impl ScanEventSink for CandidateCountSink {
        async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
            if matches!(event, ScanEvent::CandidateFound(_)) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
            Ok(())
        }
    }

    let temp = tempfile::tempdir().expect("tempdir");
    build_reference_tree_on_disk(temp.path());
    RealFileSystem::new()
        .scan(
            &[temp.path().to_path_buf()],
            &wg_domain::rules::RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            Arc::new(CandidateCountSink(counting.clone())),
        )
        .await
        .unwrap();
    let real_candidate_count = counting.load(Ordering::SeqCst);

    let counting_in_memory = Arc::new(AtomicU64::new(0));
    let in_memory_root = PathBuf::from("workspace_root");
    let in_memory_fs = InMemoryFileSystem::new();
    build_reference_tree_in_memory(&in_memory_fs, &in_memory_root);
    in_memory_fs
        .scan(
            &[in_memory_root],
            &wg_domain::rules::RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            Arc::new(CandidateCountSink(counting_in_memory.clone())),
        )
        .await
        .unwrap();

    assert_eq!(
        real_candidate_count,
        counting_in_memory.load(Ordering::SeqCst)
    );
    // node_modules et src sont des dossiers de premier niveau ; package.json est un fichier isolé et
    // n'en est pas un (voir wg-infra-fs::walk_parallel_fs / wg-testkit::in_memory_fs).
    assert_eq!(real_candidate_count, 2);
}
