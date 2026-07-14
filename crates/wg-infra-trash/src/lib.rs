//! Adaptateur `TrashPort` (docs/06-roadmap.md Phase 6) : corbeille système par OS via la crate `trash`
//! (Corbeille Windows, `.Trash` macOS, spécification XDG Trash Linux — docs/08-dependances.md). Les appels
//! de `trash`/`std::fs` sont synchrones et potentiellement bloquants (syscalls OS) : enveloppés dans
//! `spawn_blocking` pour ne jamais bloquer le runtime Tokio.
//!
//! Contrat de traitement par lot : comme la crate `trash` elle-même, `move_to_trash`/`delete_permanently`
//! traitent le slice de chemins fourni comme un seul lot (succès ou échec pour tout l'appel) — un appelant
//! qui a besoin qu'un échec sur un candidat n'affecte pas les autres (docs/06 Phase 6, jalon mesurable) doit
//! appeler ces méthodes une fois par candidat, jamais en un seul lot mélangeant plusieurs candidats
//! indépendants. C'est la responsabilité de `ExecuteCleanupUseCase`, pas de cet adaptateur.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use chrono::Utc;

use wg_domain::errors::DomainError;
use wg_domain::ports::{TrashPort, TrashReceipt};

pub struct SystemTrash;

impl SystemTrash {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SystemTrash {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TrashPort for SystemTrash {
    fn is_available_for(&self, _path: &Path) -> bool {
        // La disponibilité réelle (ex. lecteur réseau sans support de corbeille) est découverte à l'appel
        // de `move_to_trash` (son échec pilote alors le repli vers `delete_permanently`, docs/02 §9)
        // plutôt que pré-vérifiée ici — cohérent avec `DryRunFileSystemDecorator::is_available_for`.
        true
    }

    async fn move_to_trash(&self, paths: &[PathBuf]) -> Result<TrashReceipt, DomainError> {
        let paths_owned = paths.to_vec();
        let first_path = paths.first().cloned().unwrap_or_default();

        tokio::task::spawn_blocking(move || trash::delete_all(&paths_owned))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
            .map_err(|error| DomainError::Io {
                path: first_path,
                message: error.to_string(),
            })?;

        Ok(TrashReceipt {
            moved_paths: paths.to_vec(),
            moved_at: Utc::now(),
        })
    }

    async fn delete_permanently(&self, paths: &[PathBuf]) -> Result<(), DomainError> {
        let paths_owned = paths.to_vec();
        tokio::task::spawn_blocking(move || {
            for path in &paths_owned {
                remove_permanently(path)?;
            }
            Ok::<(), DomainError>(())
        })
        .await
        .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }
}

fn remove_permanently(path: &Path) -> Result<(), DomainError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| DomainError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;

    let result = if metadata.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };

    result.map_err(|error| DomainError::Io {
        path: path.to_path_buf(),
        message: error.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn moving_a_real_file_to_the_system_trash_removes_it_from_its_original_location() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file_path = dir.path().join("delete_me.txt");
        std::fs::write(&file_path, b"content").expect("write");

        let trash_port = SystemTrash::new();
        let receipt = trash_port
            .move_to_trash(std::slice::from_ref(&file_path))
            .await
            .expect("move_to_trash must succeed");

        assert_eq!(receipt.moved_paths, vec![file_path.clone()]);
        assert!(
            !file_path.exists(),
            "the file must no longer exist at its original location"
        );
    }

    #[tokio::test]
    async fn moving_a_real_directory_to_the_system_trash_removes_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let target_dir = dir.path().join("node_modules");
        std::fs::create_dir_all(target_dir.join("some-package")).expect("mkdir");
        std::fs::write(
            target_dir.join("some-package/index.js"),
            b"module.exports = {};",
        )
        .expect("write");

        let trash_port = SystemTrash::new();
        trash_port
            .move_to_trash(std::slice::from_ref(&target_dir))
            .await
            .expect("move_to_trash must succeed");

        assert!(
            !target_dir.exists(),
            "the directory must no longer exist at its original location"
        );
    }

    #[tokio::test]
    async fn deleting_a_file_permanently_removes_it_without_using_the_trash() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file_path = dir.path().join("large_dump.sql");
        std::fs::write(&file_path, b"CREATE TABLE t (id INT);").expect("write");

        let trash_port = SystemTrash::new();
        trash_port
            .delete_permanently(std::slice::from_ref(&file_path))
            .await
            .expect("delete_permanently must succeed");

        assert!(!file_path.exists());
    }

    #[tokio::test]
    async fn deleting_a_directory_permanently_removes_it_recursively() {
        let dir = tempfile::tempdir().expect("tempdir");
        let target_dir = dir.path().join("target");
        std::fs::create_dir_all(target_dir.join("debug")).expect("mkdir");
        std::fs::write(target_dir.join("debug/app.exe"), b"binary").expect("write");

        let trash_port = SystemTrash::new();
        trash_port
            .delete_permanently(std::slice::from_ref(&target_dir))
            .await
            .expect("delete_permanently must succeed");

        assert!(!target_dir.exists());
    }

    #[tokio::test]
    async fn deleting_a_path_that_does_not_exist_permanently_reports_an_io_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("does-not-exist");

        let trash_port = SystemTrash::new();
        let result = trash_port
            .delete_permanently(std::slice::from_ref(&missing))
            .await;

        assert!(matches!(result, Err(DomainError::Io { .. })));
    }

    #[test]
    fn is_available_for_is_permissive_in_v1() {
        let trash_port = SystemTrash::new();
        assert!(trash_port.is_available_for(Path::new("/any/path")));
    }
}
