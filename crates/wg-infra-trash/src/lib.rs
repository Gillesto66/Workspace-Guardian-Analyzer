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
use wg_domain::ports::{TrashLocation, TrashPort, TrashReceipt};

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

    /// Localise un élément dans la corbeille système à partir de son chemin d'origine (Phase 14,
    /// docs/adr/0012) — vérification technique préalable documentée dans cette même ADR : le crate `trash`
    /// n'expose une capacité de listing (`os_limited`) que sur Windows/Linux, jamais macOS.
    async fn locate_in_trash(&self, original_path: &Path) -> Result<TrashLocation, DomainError> {
        let original_path = original_path.to_path_buf();
        tokio::task::spawn_blocking(move || locate_in_trash_sync(&original_path))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }
}

/// Windows/Linux (BSD compris) : `trash::os_limited::list()` énumère les éléments réellement présents dans
/// la corbeille, appariés à leur chemin d'origine via `TrashItem::original_path()` — la même méthode que
/// les tests du crate `trash` lui-même utilisent pour valider `restore_all` (docs/adr/0012).
#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
fn locate_in_trash_sync(original_path: &Path) -> Result<TrashLocation, DomainError> {
    let items = trash::os_limited::list()
        .map_err(|error| DomainError::Unexpected(format!("liste de la corbeille : {error}")))?;

    let normalized_query = normalize_for_lookup(original_path);
    let Some(item) = items.iter().find(|item| {
        let candidate = item.original_path();
        candidate.as_path() == original_path
            || normalize_for_lookup(&candidate) == normalized_query
            || stem_matches_within_same_directory(&candidate, original_path)
    }) else {
        return Ok(TrashLocation::NotFound);
    };

    Ok(
        match resolve_current_trash_path(item).filter(|path| path.exists()) {
            Some(path) => TrashLocation::ExactItem(path),
            None => TrashLocation::NotFound,
        },
    )
}

/// Comparaison stricte de secours : sur Windows, `%TEMP%` peut résoudre vers un nom court 8.3 (ex.
/// `RUNNER~1` pour le compte `runneradmin` des runners GitHub Actions, dont le nom dépasse 8 caractères),
/// alors que le Shell Windows enregistre le chemin d'origine de la corbeille sous sa forme longue —
/// une comparaison stricte des deux échouerait pour le même fichier. Le dossier parent existe toujours
/// (seul le fichier a été déplacé) : on le résout vers sa forme canonique avant de comparer, et on
/// met les deux côtés en minuscules (NTFS est insensible à la casse). Sans effet sur `resolve_current_trash_path`,
/// qui continue d'utiliser le chemin réel de la corbeille (`item.id`), jamais cette forme normalisée.
#[cfg(windows)]
fn normalize_for_lookup(path: &Path) -> PathBuf {
    let resolved = match (path.parent(), path.file_name()) {
        (Some(parent), Some(file_name)) => match std::fs::canonicalize(parent) {
            Ok(canonical_parent) => strip_verbatim_prefix(canonical_parent).join(file_name),
            Err(_) => path.to_path_buf(),
        },
        _ => path.to_path_buf(),
    };
    PathBuf::from(resolved.to_string_lossy().to_ascii_lowercase())
}

/// Repli additionnel observé en CI (runner Windows, 2026) : `item.original_path()` peut revenir amputé de
/// son extension pour un fichier de type "connu" de l'Explorateur (ex. `.txt`) — un comportement de l'API
/// Shell sous-jacente à `trash::os_limited::list()` (probablement une variante `SIGDN` qui masque les
/// extensions connues), pas une régression de `normalize_for_lookup` ci-dessus. Dernier recours seulement,
/// après l'égalité stricte et la normalisation court/long-nom+casse : même dossier normalisé et même nom
/// de fichier hors extension. Gated identiquement à son unique appelant (`locate_in_trash_sync` ci-dessus) :
/// `normalize_for_lookup`, dont elle dépend, n'existe pas sur macOS.
#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
fn stem_matches_within_same_directory(candidate: &Path, query: &Path) -> bool {
    let candidate = normalize_for_lookup(candidate);
    let query = normalize_for_lookup(query);
    match (
        candidate.parent(),
        query.parent(),
        candidate.file_stem(),
        query.file_stem(),
    ) {
        (Some(candidate_parent), Some(query_parent), Some(candidate_stem), Some(query_stem)) => {
            candidate_parent == query_parent && candidate_stem == query_stem
        }
        _ => false,
    }
}

#[cfg(windows)]
fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    match path.to_str() {
        Some(text) => PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text)),
        None => path,
    }
}

/// Linux/BSD : la spécification XDG Trash n'a pas d'équivalent au nommage court 8.3 de Windows — la
/// comparaison stricte suffit déjà, cette fonction ne fait qu'harmoniser la forme de l'appel.
#[cfg(all(unix, not(target_os = "macos")))]
fn normalize_for_lookup(path: &Path) -> PathBuf {
    path.to_path_buf()
}

/// Sur Windows, `TrashItem.id` est directement un chemin réel (`SIGDN_DESKTOPABSOLUTEPARSING`, ex.
/// `C:\$Recycle.Bin\<SID>\$R....ext`) — utilisable tel quel.
#[cfg(windows)]
fn resolve_current_trash_path(item: &trash::TrashItem) -> Option<PathBuf> {
    Some(PathBuf::from(item.id.clone()))
}

/// Sur Linux (spécification XDG Trash), `TrashItem.id` est le chemin du fichier de métadonnées
/// (`<dossier_corbeille>/info/<nom>.trashinfo`), pas celui du contenu réel — le crate `trash` ne l'expose
/// jamais publiquement. Dérivation imposée par la spécification elle-même (`<dossier_corbeille>/files/<nom>`
/// est le fichier jumeau garanti par le format), pas un contournement d'API privée — documenté explicitement
/// dans docs/adr/0012 comme une reconstruction assumée, pas une garantie du crate.
#[cfg(all(unix, not(target_os = "macos")))]
fn resolve_current_trash_path(item: &trash::TrashItem) -> Option<PathBuf> {
    let info_path = Path::new(&item.id);
    let trash_folder = info_path.parent()?.parent()?;
    let name_in_trash = info_path.file_stem()?;
    Some(trash_folder.join("files").join(name_in_trash))
}

/// macOS : le crate `trash` 5.2.6 n'expose aucune capacité de listing pour cette cible (`os_limited`
/// n'existe pas sur macOS) — repli documenté (docs/adr/0012), jamais un échec silencieux : seule la racine
/// de la corbeille système peut être ouverte, jamais un élément précis.
#[cfg(target_os = "macos")]
fn locate_in_trash_sync(_original_path: &Path) -> Result<TrashLocation, DomainError> {
    let trash_root = directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().join(".Trash"))
        .ok_or_else(|| {
            DomainError::Unexpected(
                "répertoire personnel introuvable pour localiser la corbeille".to_string(),
            )
        })?;
    Ok(TrashLocation::TrashRootOnly(trash_root))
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

    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    #[test]
    fn stem_matches_within_same_directory_matches_the_same_stem_with_a_different_extension() {
        let dir = tempfile::tempdir().expect("tempdir");
        let query = dir.path().join("locate_me.txt");
        // Simule un `original_path()` renvoyé sans extension par l'API Shell (repli observé en CI).
        let candidate_without_extension = dir.path().join("locate_me");

        assert!(stem_matches_within_same_directory(
            &candidate_without_extension,
            &query,
        ));
    }

    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    #[test]
    fn stem_matches_within_same_directory_never_matches_a_genuinely_different_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let query = dir.path().join("locate_me.txt");
        let unrelated_file = dir.path().join("something_else.txt");

        assert!(!stem_matches_within_same_directory(&unrelated_file, &query));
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

    /// Windows/Linux uniquement (docs/adr/0012) : sur macOS, `locate_in_trash` ne peut par construction
    /// jamais distinguer un chemin réellement passé par la corbeille d'un chemin qui n'y a jamais été —
    /// il retombe toujours sur `TrashRootOnly`, contrat déjà couvert par
    /// `locating_on_macos_always_falls_back_to_the_trash_root` ci-dessous.
    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    #[tokio::test]
    async fn locating_a_path_never_moved_to_trash_reports_not_found() {
        let trash_port = SystemTrash::new();
        let result = trash_port
            .locate_in_trash(Path::new("/definitely/never/trashed/by/this/test"))
            .await
            .expect("locate_in_trash must not error for an unknown path");

        assert_eq!(result, TrashLocation::NotFound);
    }

    /// Windows/Linux (docs/adr/0012) : `trash::os_limited::list()` doit retrouver un fichier réellement
    /// déplacé, avec un chemin qui existe encore réellement dans la corbeille.
    ///
    /// Quelques tentatives rapprochées avant de conclure à un échec : sur certains runners CI, la
    /// corbeille système (métadonnées Shell sur Windows, `.trashinfo` XDG sur Linux) n'est pas forcément
    /// interrogeable en lecture dans l'instant qui suit exactement le déplacement — jamais un délai
    /// perceptible dans l'usage réel de "Localiser dans la corbeille" (déclenché bien après coup, jamais
    /// dans la même fraction de seconde que le déplacement). Si le fichier reste introuvable malgré les
    /// tentatives, le message d'échec inclut le contenu brut de la corbeille pour permettre un diagnostic
    /// définitif plutôt qu'une nouvelle supposition.
    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    #[tokio::test]
    async fn locating_a_file_actually_moved_to_the_real_trash_finds_its_current_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file_path = dir.path().join("locate_me.txt");
        std::fs::write(&file_path, b"content").expect("write");

        let trash_port = SystemTrash::new();
        trash_port
            .move_to_trash(std::slice::from_ref(&file_path))
            .await
            .expect("move_to_trash must succeed");

        let mut result = trash_port
            .locate_in_trash(&file_path)
            .await
            .expect("locate_in_trash must succeed");
        for _ in 0..9 {
            if matches!(result, TrashLocation::ExactItem(_)) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            result = trash_port
                .locate_in_trash(&file_path)
                .await
                .expect("locate_in_trash must succeed");
        }

        match result {
            TrashLocation::ExactItem(path) => {
                assert!(path.exists(), "the resolved trash path must actually exist");
            }
            other => {
                let items = trash::os_limited::list().unwrap_or_default();
                let originals: Vec<PathBuf> =
                    items.iter().map(|item| item.original_path()).collect();
                panic!(
                    "expected ExactItem, got {other:?} after retries; queried path = {file_path:?}; \
                     trash currently lists {} item(s) with original_path = {originals:?}",
                    items.len()
                );
            }
        }
    }

    /// macOS (docs/adr/0012) : le crate `trash` n'expose aucune capacité de listing sur cette cible — le
    /// repli documenté doit toujours être retourné, jamais un échec silencieux.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn locating_on_macos_always_falls_back_to_the_trash_root() {
        let trash_port = SystemTrash::new();
        let result = trash_port
            .locate_in_trash(Path::new("/any/original/path"))
            .await
            .expect("locate_in_trash must succeed even without a precise match");

        assert!(matches!(result, TrashLocation::TrashRootOnly(_)));
    }
}
