//! Parcours parallèle en streaming pour peser un répertoire (`wg size`, mesure des cibles d'espace).
//!
//! Pourquoi un visiteur par thread plutôt qu'un compteur atomique partagé : chaque thread de
//! `ignore::WalkParallel` accumule localement (aucune contention par fichier) et ne fusionne qu'une
//! fois, à sa destruction. La mémoire reste bornée au nombre d'enfants directs de la racine, quel que soit
//! le nombre de fichiers parcourus — aucune liste de chemins n'est conservée.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use async_trait::async_trait;
use ignore::{DirEntry, ParallelVisitor, ParallelVisitorBuilder, WalkBuilder, WalkState};
use wg_domain::errors::DomainError;
use wg_domain::ports::DirectorySizePort;
use wg_domain::toolkit::directory_size::{DirectoryChildSize, DirectorySizeReport};

use crate::process::elapsed_ms;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TreeTotals {
    pub bytes: u64,
    pub files: u64,
    pub dirs: u64,
    pub inaccessible: u64,
}

impl TreeTotals {
    fn merge(&mut self, other: TreeTotals) {
        self.bytes += other.bytes;
        self.files += other.files;
        self.dirs += other.dirs;
        self.inaccessible += other.inaccessible;
    }
}

#[derive(Default)]
struct ChildTotals {
    is_dir: bool,
    bytes: u64,
    files: u64,
}

#[derive(Default)]
struct Accumulator {
    totals: TreeTotals,
    children: HashMap<OsString, ChildTotals>,
}

impl Accumulator {
    fn merge(&mut self, other: Accumulator) {
        self.totals.merge(other.totals);
        for (name, child) in other.children {
            let entry = self.children.entry(name).or_default();
            entry.is_dir |= child.is_dir;
            entry.bytes += child.bytes;
            entry.files += child.files;
        }
    }
}

struct Visitor<'shared> {
    root: &'shared Path,
    track_children: bool,
    local: Accumulator,
    shared: &'shared Mutex<Accumulator>,
}

impl ParallelVisitor for Visitor<'_> {
    fn visit(&mut self, entry: Result<DirEntry, ignore::Error>) -> WalkState {
        let Ok(entry) = entry else {
            self.local.totals.inaccessible += 1;
            return WalkState::Continue;
        };
        if entry.depth() == 0 {
            return WalkState::Continue;
        }
        let Some(file_type) = entry.file_type() else {
            return WalkState::Continue;
        };
        if file_type.is_symlink() {
            return WalkState::Continue;
        }

        let child = self
            .track_children
            .then(|| first_component(self.root, entry.path()))
            .flatten();
        if file_type.is_dir() {
            self.local.totals.dirs += 1;
            if let (Some(name), 1) = (child, entry.depth()) {
                self.local.children.entry(name).or_default().is_dir = true;
            }
            return WalkState::Continue;
        }

        let size = match entry.metadata() {
            Ok(metadata) => metadata.len(),
            Err(_) => {
                self.local.totals.inaccessible += 1;
                return WalkState::Continue;
            }
        };
        self.local.totals.bytes += size;
        self.local.totals.files += 1;
        if let Some(name) = child {
            let totals = self.local.children.entry(name).or_default();
            totals.bytes += size;
            totals.files += 1;
        }
        WalkState::Continue
    }
}

impl Drop for Visitor<'_> {
    fn drop(&mut self) {
        let local = std::mem::take(&mut self.local);
        if let Ok(mut shared) = self.shared.lock() {
            shared.merge(local);
        }
    }
}

struct Builder<'shared> {
    root: &'shared Path,
    track_children: bool,
    shared: &'shared Mutex<Accumulator>,
}

impl<'shared> ParallelVisitorBuilder<'shared> for Builder<'shared> {
    fn build(&mut self) -> Box<dyn ParallelVisitor + 'shared> {
        Box::new(Visitor {
            root: self.root,
            track_children: self.track_children,
            local: Accumulator::default(),
            shared: self.shared,
        })
    }
}

fn first_component(root: &Path, path: &Path) -> Option<OsString> {
    match path.strip_prefix(root).ok()?.components().next()? {
        Component::Normal(name) => Some(name.to_os_string()),
        _ => None,
    }
}

fn walk(root: &Path, track_children: bool) -> Accumulator {
    let shared = Mutex::new(Accumulator::default());
    let walker = WalkBuilder::new(root)
        .standard_filters(false)
        .hidden(false)
        .follow_links(false)
        .build_parallel();
    walker.visit(&mut Builder {
        root,
        track_children,
        shared: &shared,
    });
    shared.into_inner().unwrap_or_default()
}

/// Totaux d'une arborescence ; une racine absente donne des totaux nuls.
pub fn measure_tree(root: &Path) -> TreeTotals {
    if !root.exists() {
        return TreeTotals::default();
    }
    walk(root, false).totals
}

pub fn measure_with_children(root: &Path) -> Result<DirectorySizeReport, DomainError> {
    let metadata = std::fs::metadata(root).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => DomainError::PathNotFound {
            path: root.to_path_buf(),
        },
        std::io::ErrorKind::PermissionDenied => DomainError::PermissionDenied {
            path: root.to_path_buf(),
        },
        _ => DomainError::Io {
            path: root.to_path_buf(),
            message: error.to_string(),
        },
    })?;
    if !metadata.is_dir() {
        return Err(DomainError::Io {
            path: root.to_path_buf(),
            message: "ce chemin n'est pas un répertoire".to_string(),
        });
    }

    let started = Instant::now();
    let accumulator = walk(root, true);
    let children = accumulator
        .children
        .into_iter()
        .map(|(name, totals)| DirectoryChildSize {
            path: root.join(&name),
            name: name.to_string_lossy().into_owned(),
            is_dir: totals.is_dir,
            size_bytes: totals.bytes,
            file_count: totals.files,
        })
        .collect();

    Ok(DirectorySizeReport {
        root: root.to_path_buf(),
        total_bytes: accumulator.totals.bytes,
        file_count: accumulator.totals.files,
        dir_count: accumulator.totals.dirs,
        inaccessible_count: accumulator.totals.inaccessible,
        children,
        elapsed_ms: elapsed_ms(started),
    })
}

pub struct ParallelDirectorySizer;

#[async_trait]
impl DirectorySizePort for ParallelDirectorySizer {
    async fn measure(&self, root: &Path) -> Result<DirectorySizeReport, DomainError> {
        let root: PathBuf = root.to_path_buf();
        tokio::task::spawn_blocking(move || measure_with_children(&root))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn aggregates_totals_per_direct_child() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("big/nested")).unwrap();
        fs::write(dir.path().join("big/nested/a.bin"), vec![0_u8; 3000]).unwrap();
        fs::write(dir.path().join("big/b.bin"), vec![0_u8; 1000]).unwrap();
        fs::write(dir.path().join("small.txt"), vec![0_u8; 10]).unwrap();

        let report = measure_with_children(dir.path()).unwrap();

        assert_eq!(report.total_bytes, 4010);
        assert_eq!(report.file_count, 3);
        assert_eq!(report.dir_count, 2);
        let big = report
            .children
            .iter()
            .find(|child| child.name == "big")
            .unwrap();
        assert!(big.is_dir);
        assert_eq!(big.size_bytes, 4000);
        assert_eq!(big.file_count, 2);
        let small = report
            .children
            .iter()
            .find(|child| child.name == "small.txt")
            .unwrap();
        assert!(!small.is_dir);
    }

    #[test]
    fn hidden_and_gitignored_files_are_counted() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".gitignore"), "ignored.bin\n").unwrap();
        fs::write(dir.path().join("ignored.bin"), vec![0_u8; 100]).unwrap();
        fs::write(dir.path().join(".hidden"), vec![0_u8; 50]).unwrap();

        let totals = measure_tree(dir.path());
        assert_eq!(totals.files, 3);
    }

    #[test]
    fn missing_root_is_reported_as_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        assert!(matches!(
            measure_with_children(&missing),
            Err(DomainError::PathNotFound { .. })
        ));
        assert_eq!(measure_tree(&missing), TreeTotals::default());
    }
}
