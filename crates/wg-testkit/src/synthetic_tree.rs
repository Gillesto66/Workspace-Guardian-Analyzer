//! Génération déterministe (seedable) d'arbres de test synthétiques (docs/07-tests-acceptation.md §4).
//! Mêmes noms/tailles/profondeurs pour une seed donnée — essentiel pour que les benchmarks
//! non-régressifs soient comparables d'un run à l'autre.

use std::path::{Path, PathBuf};

use crate::in_memory_fs::InMemoryFileSystem;

/// Spécification d'un arbre synthétique réaliste : mélange de profondeurs, une fraction de liens
/// symboliques et de dossiers inaccessibles pour ne pas biaiser les mesures vers le seul cas nominal.
#[derive(Debug, Clone)]
pub struct SyntheticTreeSpec {
    pub root: PathBuf,
    pub entry_count: usize,
    pub max_depth: usize,
    pub seed: u64,
    /// Probabilité qu'une entrée nouvellement créée soit un répertoire plutôt qu'un fichier.
    pub directory_ratio: f64,
    pub symlink_fraction: f64,
    pub permission_denied_fraction: f64,
    pub max_file_size_bytes: u64,
}

impl SyntheticTreeSpec {
    pub fn new(root: impl Into<PathBuf>, entry_count: usize, max_depth: usize, seed: u64) -> Self {
        Self {
            root: root.into(),
            entry_count,
            max_depth,
            seed,
            directory_ratio: 0.12,
            symlink_fraction: 0.01,
            permission_denied_fraction: 0.001,
            max_file_size_bytes: 5_000_000,
        }
    }
}

struct DirNode {
    path: PathBuf,
    depth: usize,
}

/// Construit un `InMemoryFileSystem` peuplé selon la spécification donnée, de façon déterministe pour
/// une même seed (docs/06-roadmap.md Phase 0, générateur `xtask generate-fixtures`).
pub fn build_in_memory(spec: &SyntheticTreeSpec) -> InMemoryFileSystem {
    let fs = InMemoryFileSystem::new();
    let mut rng = fastrand::Rng::with_seed(spec.seed);

    fs.insert_dir(&spec.root);
    let mut directories = vec![DirNode {
        path: spec.root.clone(),
        depth: 0,
    }];
    let mut created_paths: Vec<PathBuf> = vec![spec.root.clone()];

    for i in 0..spec.entry_count {
        let parent_index = rng.usize(..directories.len());
        let parent = &directories[parent_index];

        let make_directory = parent.depth < spec.max_depth && rng.f64() < spec.directory_ratio;
        let entry_path = parent.path.join(format!("entry_{i:08}"));

        if make_directory {
            fs.insert_dir(&entry_path);
            directories.push(DirNode {
                path: entry_path.clone(),
                depth: parent.depth + 1,
            });
            created_paths.push(entry_path.clone());

            if rng.f64() < spec.permission_denied_fraction {
                fs.mark_permission_denied(&entry_path);
            }
        } else if !created_paths.is_empty() && rng.f64() < spec.symlink_fraction {
            let target_index = rng.usize(..created_paths.len());
            fs.insert_symlink(&entry_path, &created_paths[target_index]);
            created_paths.push(entry_path);
        } else {
            let size = rng.u64(0..=spec.max_file_size_bytes);
            fs.insert_file(&entry_path, size);
            created_paths.push(entry_path);
        }
    }

    fs
}

/// Matérialise l'arbre sur disque réel : répertoires réels + fichiers creux (`set_len`, sans écrire de
/// contenu, pour rester rapide même à un million d'entrées). Les liens symboliques et les permissions
/// restreintes ne sont pas reproduits sur disque (nécessiteraient des privilèges élevés selon l'OS) —
/// réservé à une validation croisée ponctuelle contre `RealFileSystem`
/// (docs/07-tests-acceptation.md §4.2), pas exécuté par la suite de tests automatisée courante.
pub fn materialize_on_disk(spec: &SyntheticTreeSpec, output_root: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(output_root)?;
    let mut rng = fastrand::Rng::with_seed(spec.seed);

    struct DirOnDisk {
        path: PathBuf,
        depth: usize,
    }

    let mut directories = vec![DirOnDisk {
        path: output_root.to_path_buf(),
        depth: 0,
    }];
    let mut count = 0u64;

    for i in 0..spec.entry_count {
        let parent_index = rng.usize(..directories.len());
        let (parent_path, parent_depth) = {
            let parent = &directories[parent_index];
            (parent.path.clone(), parent.depth)
        };

        let make_directory = parent_depth < spec.max_depth && rng.f64() < spec.directory_ratio;
        let entry_path = parent_path.join(format!("entry_{i:08}"));

        if make_directory {
            std::fs::create_dir_all(&entry_path)?;
            directories.push(DirOnDisk {
                path: entry_path,
                depth: parent_depth + 1,
            });
        } else {
            let size = rng.u64(0..=spec.max_file_size_bytes);
            let file = std::fs::File::create(&entry_path)?;
            file.set_len(size)?;
        }
        count += 1;
    }

    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    use async_trait::async_trait;
    use wg_domain::entities::ScanOptions;
    use wg_domain::events::ScanEvent;
    use wg_domain::ports::{FileSystemPort, ScanEventSink};
    use wg_domain::{CancellationToken, DomainError};

    struct FinalStats(Arc<AtomicU64>);

    #[async_trait]
    impl ScanEventSink for FinalStats {
        async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
            if let ScanEvent::Completed(stats) = event {
                self.0.store(
                    stats.files_scanned + stats.directories_scanned,
                    Ordering::SeqCst,
                );
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn same_seed_produces_the_same_entry_count() {
        let spec = SyntheticTreeSpec::new("root", 500, 6, 42);

        let fs_a = build_in_memory(&spec);
        let fs_b = build_in_memory(&spec);

        let total = Arc::new(AtomicU64::new(0));
        fs_a.scan(
            &[PathBuf::from("root")],
            &wg_domain::rules::RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            Arc::new(FinalStats(total.clone())),
        )
        .await
        .unwrap();
        let total_a = total.load(Ordering::SeqCst);

        let total_b_holder = Arc::new(AtomicU64::new(0));
        fs_b.scan(
            &[PathBuf::from("root")],
            &wg_domain::rules::RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            Arc::new(FinalStats(total_b_holder.clone())),
        )
        .await
        .unwrap();

        assert_eq!(total_a, total_b_holder.load(Ordering::SeqCst));
        assert!(total_a > 0);
    }
}
