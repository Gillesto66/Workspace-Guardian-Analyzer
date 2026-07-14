//! Jalon Phase 1 (docs/06-roadmap.md) : "`dry_run_never_writes.rs` prouve [...] qu'un cycle scan →
//! classification → 'suppression' en mode dry-run ne déclenche **aucun** appel réel."
//!
//! `DryRunFileSystemDecorator` implémente lui-même `TrashPort` (ADR 0005) : il n'existe, par
//! construction, aucune implémentation réelle de `TrashPort` à qui il pourrait déléguer une écriture —
//! la preuve la plus directe est donc de vérifier qu'après un appel `move_to_trash`/`delete_permanently`
//! sur le décorateur, les fichiers réels sur disque existent toujours, intacts.

use std::sync::Arc;

use wg_domain::ports::{FileSystemPort, TrashPort};
use wg_infra_fs::{DryRunFileSystemDecorator, RealFileSystem};

#[tokio::test]
async fn move_to_trash_never_touches_the_real_disk() {
    let temp = tempfile::tempdir().expect("tempdir");
    let target_dir = temp.path().join("node_modules");
    std::fs::create_dir_all(&target_dir).unwrap();
    let file_path = target_dir.join("package.json");
    std::fs::write(&file_path, b"{}").unwrap();

    let real: Arc<dyn FileSystemPort> = Arc::new(RealFileSystem::new());
    let decorator = DryRunFileSystemDecorator::new(real);

    let receipt = decorator
        .move_to_trash(std::slice::from_ref(&target_dir))
        .await
        .expect("dry-run move must succeed");
    assert_eq!(receipt.moved_paths, vec![target_dir.clone()]);

    assert!(
        target_dir.exists(),
        "the directory must still exist after a dry-run move_to_trash"
    );
    assert!(
        file_path.exists(),
        "the file must still exist after a dry-run move_to_trash"
    );
    assert_eq!(std::fs::read(&file_path).unwrap(), b"{}");
}

#[tokio::test]
async fn delete_permanently_never_touches_the_real_disk() {
    let temp = tempfile::tempdir().expect("tempdir");
    let file_path = temp.path().join("large_dump.sql");
    std::fs::write(&file_path, b"CREATE TABLE t (id INT);").unwrap();

    let real: Arc<dyn FileSystemPort> = Arc::new(RealFileSystem::new());
    let decorator = DryRunFileSystemDecorator::new(real);

    decorator
        .delete_permanently(std::slice::from_ref(&file_path))
        .await
        .expect("dry-run delete must succeed");

    assert!(
        file_path.exists(),
        "the file must still exist after a dry-run delete_permanently"
    );
}

#[tokio::test]
async fn dry_run_reads_still_reflect_the_real_disk_state() {
    let temp = tempfile::tempdir().expect("tempdir");
    std::fs::write(temp.path().join("readme.md"), b"hello").unwrap();

    let real: Arc<dyn FileSystemPort> = Arc::new(RealFileSystem::new());
    let decorator = DryRunFileSystemDecorator::new(real);

    // Les lectures passent intégralement (le rapport dry-run doit refléter l'état réel du disque,
    // ADR 0005) : `read_dir_shallow` sur le décorateur voit bien le fichier réellement présent.
    let entries = decorator.read_dir_shallow(temp.path()).await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "readme.md");
}
