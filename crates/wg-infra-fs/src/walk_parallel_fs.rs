//! `RealFileSystem` : adaptateur de production de `FileSystemPort` (docs/02-architecture.md §4.1-4.4).
//! Parcours parallèle via `ignore::WalkParallel` (+ Rayon en interne à la crate `ignore`), détection
//! contextuelle par écosystème avec pruning (Phase 2, docs/05-moteur-regles.md), annulation sous 200 ms
//! via `CancellationToken`, réduction automatique du parallélisme sur disque rotatif/réseau.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::SystemTime;

use async_trait::async_trait;
use chrono::Utc;
use ignore::{WalkBuilder, WalkState};
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use tokio::sync::mpsc;

use wg_domain::entities::{
    CandidateKind, CandidateOrigin, CleanupCandidate, CleanupCategory, EntryInfo, EntryKind,
    EntryMetadata, ScanCheckpoint, ScanOptions, ScanStats,
};
use wg_domain::events::{ScanEvent, ScanWarning};
use wg_domain::ports::{FileSystemPort, PluginDetectorPort, ScanEventSink};
use wg_domain::rules::{CleanupTarget, RuleSet};
use wg_domain::services::heuristic_detectors::{self, HeuristicDetector, HeuristicMatch};
use wg_domain::services::rules_engine::{self, EcosystemMatcher};
use wg_domain::value_objects::{CandidateId, Confidence, FileSize, RiskLevel, ScanSessionId};
use wg_domain::{CancellationToken, DomainError};

use crate::mount_detection::{detect_mount_kind, MountKind};
use crate::symlink_guard::classify_walk_error;

/// Combien d'entrées traitées entre deux émissions de `ScanEvent::Progress` (coalescing léger côté
/// moteur ; le coalescing fin pour l'UI Tauri est une responsabilité de la Phase 5).
const PROGRESS_BATCH: u64 = 4096;

/// Parallélisme réduit appliqué dès qu'une racine est détectée comme réseau ou rotative
/// (docs/01-risques-cas-limites.md §3/§6).
const REDUCED_PARALLELISM: usize = 2;

/// Sous-arbres déjà reconnus comme cible d'une règle, partagés entre les threads du parcours.
///
/// Pourquoi un `RwLock<HashSet>` consulté ancêtre par ancêtre : chaque entrée visitée doit savoir si elle
/// se trouve sous une cible. Un `Mutex<Vec>` parcouru linéairement sérialisait les threads et coûtait
/// `O(cibles)` par entrée (195 s-thread mesurées sur 207 000 fichiers et environ 300 cibles). Les
/// écritures sont rares (une par cible trouvée) ; les lectures, partagées, coûtent `O(profondeur)`.
#[derive(Default)]
struct PrunedRoots(RwLock<HashSet<PathBuf>>);

impl PrunedRoots {
    fn contains_ancestor_of(&self, path: &Path) -> bool {
        let roots = self.0.read().unwrap_or_else(PoisonError::into_inner);
        !roots.is_empty() && path.ancestors().any(|ancestor| roots.contains(ancestor))
    }

    fn insert(&self, root: PathBuf) {
        self.0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(root);
    }
}

#[derive(Default)]
pub struct RealFileSystem {
    /// Tier 2 du moteur de règles (docs/adr/0009) : collaborateur optionnel, absent par défaut. Ajouté
    /// via une méthode additive (`with_plugin_detector`) plutôt qu'un paramètre de `new()` — même pattern
    /// que `ScanWorkspaceUseCase::with_checkpoint_repository` (docs/adr/0008) : les sites d'appel
    /// existants de `RealFileSystem::new()` restent inchangés.
    plugin_detector: Option<Arc<dyn PluginDetectorPort>>,
}

impl RealFileSystem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Active le Tier 2 pour cette instance (docs/adr/0009). Sans cet appel, `plugin_detector` reste
    /// `None` et le parcours n'exécute jamais aucun plugin — coût nul par défaut.
    pub fn with_plugin_detector(mut self, detector: Arc<dyn PluginDetectorPort>) -> Self {
        self.plugin_detector = Some(detector);
        self
    }

    fn effective_parallelism(&self, roots: &[PathBuf], options: &ScanOptions) -> usize {
        let base = options.max_parallelism.unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
        });

        let needs_reduction = roots.iter().any(|root| {
            matches!(
                detect_mount_kind(root),
                MountKind::Network | MountKind::Rotational
            )
        });

        if needs_reduction {
            base.clamp(1, REDUCED_PARALLELISM)
        } else {
            base.max(1)
        }
    }
}

/// Métadonnées d'une cible de règle résolue, suffisantes pour construire un `CleanupCandidate` classifié
/// une fois sa taille agrégée connue. `plugin_id` distingue une cible résolue par le Tier 1 (`None`,
/// `EcosystemRule`) d'une cible résolue par un plugin Tier 2 (`Some(id)`, `PluginRule` — docs/adr/0009).
#[derive(Clone)]
struct ResolvedTarget {
    ecosystem_id: String,
    trigger_file: PathBuf,
    target: CleanupTarget,
    plugin_id: Option<String>,
}

impl ResolvedTarget {
    fn origin(&self) -> CandidateOrigin {
        match &self.plugin_id {
            Some(plugin_id) => CandidateOrigin::PluginRule {
                plugin_id: plugin_id.clone(),
                ecosystem_id: self.ecosystem_id.clone(),
                trigger_file: self.trigger_file.clone(),
                rule_target_id: self.target.id.clone(),
            },
            None => CandidateOrigin::EcosystemRule {
                ecosystem_id: self.ecosystem_id.clone(),
                trigger_file: self.trigger_file.clone(),
                rule_target_id: self.target.id.clone(),
            },
        }
    }
}

enum InternalUpdate {
    Directory {
        top_level: Option<PathBuf>,
    },
    File {
        path: PathBuf,
        size: u64,
    },
    SymlinkSkipped,
    Warning(ScanWarning),
    EcosystemDetected {
        root: PathBuf,
        ecosystem_id: String,
        trigger_file: PathBuf,
    },
    RuleTargetMatched {
        path: PathBuf,
        resolved: ResolvedTarget,
    },
    HeuristicMatched {
        path: PathBuf,
        size: u64,
        modified: SystemTime,
        detector_id: &'static str,
        matched: HeuristicMatch,
    },
    /// Fichier non pruné, non classifié par le Tier 1/2, mais éligible au hash de contenu (Phase 11,
    /// docs/adr/0010) : contrairement à `HeuristicMatched`, on ne sait pas encore s'il s'agit d'un
    /// doublon — seule la résolution de fin de scan (une fois tous les fichiers hashés) peut le dire, une
    /// fois `content_hash` comparé à celui des autres fichiers du même groupe.
    FileHashed {
        path: PathBuf,
        size: u64,
        modified: SystemTime,
        content_hash: String,
    },
    /// Un sous-arbre de premier niveau vient d'être intégralement traité (Phase 7, opt-in via
    /// `ScanOptions.enable_checkpointing`, docs/adr/0008) — n'est jamais émis par le parcours fusionné
    /// historique, seulement par `run_checkpointed_walk`.
    BucketCompleted {
        root: PathBuf,
        bucket: PathBuf,
    },
}

#[async_trait]
impl FileSystemPort for RealFileSystem {
    async fn scan(
        &self,
        roots: &[PathBuf],
        rule_set: &RuleSet,
        options: &ScanOptions,
        cancellation: CancellationToken,
        events: Arc<dyn ScanEventSink>,
    ) -> Result<(), DomainError> {
        events
            .send(ScanEvent::Started {
                session_id: ScanSessionId::new(),
                roots: roots.to_vec(),
            })
            .await?;

        let mut stats = ScanStats::default();

        for root in roots {
            if matches!(detect_mount_kind(root), MountKind::Network) {
                stats.network_paths_detected += 1;
                events
                    .send(ScanEvent::Warning(ScanWarning::NetworkFilesystemDetected {
                        path: root.clone(),
                    }))
                    .await?;
            }
        }

        let parallelism = self.effective_parallelism(roots, options);
        let (tx, mut rx) = mpsc::channel::<InternalUpdate>(2048);

        let roots_for_walk = roots.to_vec();
        let rule_set_for_walk = Arc::new(rule_set.clone());
        let plugin_detector_for_walk = self.plugin_detector.clone();
        let follow_symlinks = options.follow_symlinks;
        let respect_gitignore = options.respect_gitignore;
        let enable_checkpointing = options.enable_checkpointing;
        let resume_completed_subpaths = options.resume_completed_subpaths.clone();
        let walk_cancellation = cancellation.clone();

        let walk_handle = tokio::task::spawn_blocking(move || {
            run_parallel_walk(
                &roots_for_walk,
                &rule_set_for_walk,
                &plugin_detector_for_walk,
                follow_symlinks,
                respect_gitignore,
                parallelism,
                &walk_cancellation,
                &tx,
                enable_checkpointing,
                &resume_completed_subpaths,
            )
        });

        let mut known_directory_buckets: HashSet<PathBuf> = HashSet::new();
        let mut resolved_targets: HashMap<PathBuf, ResolvedTarget> = HashMap::new();
        let mut bucket_sizes: HashMap<PathBuf, u64> = HashMap::new();
        // Groupé par hash de contenu (Phase 11) : un groupe de longueur 1 n'est pas un doublon (résolu
        // comme un fichier non classifié ordinaire), résolu seulement une fois le parcours terminé, tous
        // les fichiers éligibles hashés (docs/adr/0010).
        let mut content_hashes: HashMap<String, Vec<(PathBuf, u64, SystemTime)>> = HashMap::new();
        let mut cancelled = false;

        while let Some(update) = rx.recv().await {
            match update {
                InternalUpdate::Directory { top_level, .. } => {
                    stats.directories_scanned += 1;
                    // Seuls les sous-dossiers de premier niveau deviennent des candidats bruts de
                    // repli (Phase 1) — un fichier isolé directement à la racine n'en est pas un.
                    if let Some(bucket) = top_level {
                        known_directory_buckets.insert(bucket);
                    }
                }
                InternalUpdate::File { path, size } => {
                    stats.files_scanned += 1;
                    stats.bytes_scanned += size;

                    if let Some(bucket) = nearest_bucket(&path, &resolved_targets, roots) {
                        *bucket_sizes.entry(bucket).or_insert(0) += size;
                    }

                    if stats.files_scanned.is_multiple_of(PROGRESS_BATCH) {
                        events.send(ScanEvent::Progress(stats.clone())).await?;
                    }
                }
                InternalUpdate::SymlinkSkipped => stats.symlinks_skipped += 1,
                InternalUpdate::BucketCompleted { root, bucket } => {
                    events
                        .send(ScanEvent::Checkpoint(ScanCheckpoint {
                            root,
                            completed_subpaths: vec![bucket],
                            saved_at: Utc::now(),
                        }))
                        .await?;
                }
                InternalUpdate::Warning(warning) => {
                    match &warning {
                        ScanWarning::PermissionDenied { .. } => stats.permission_denied += 1,
                        ScanWarning::IoError { .. } => stats.errors += 1,
                        _ => {}
                    }
                    events.send(ScanEvent::Warning(warning)).await?;
                }
                InternalUpdate::EcosystemDetected {
                    root,
                    ecosystem_id,
                    trigger_file,
                } => {
                    events
                        .send(ScanEvent::EcosystemDetected {
                            root,
                            ecosystem_id,
                            trigger_file,
                        })
                        .await?;
                }
                InternalUpdate::RuleTargetMatched { path, resolved } => {
                    bucket_sizes.entry(path.clone()).or_insert(0);
                    resolved_targets
                        .entry(path)
                        .and_modify(|existing| {
                            existing.target.risk =
                                existing.target.risk.most_restrictive(resolved.target.risk);
                        })
                        .or_insert(resolved);
                }
                InternalUpdate::HeuristicMatched {
                    path,
                    size,
                    modified,
                    detector_id,
                    matched,
                } => {
                    // Contrairement aux cibles de règle (agrégées par sous-arbre), une correspondance
                    // heuristique porte sur un fichier précis : le candidat est complet dès sa détection,
                    // émis immédiatement plutôt que différé en fin de scan (docs/02-architecture.md §4.3).
                    stats.candidates_found += 1;
                    stats.reclaimable_bytes += size;
                    let candidate = CleanupCandidate {
                        id: CandidateId::new(),
                        path,
                        kind: CandidateKind::File,
                        size: FileSize::bytes(size),
                        origin: CandidateOrigin::Heuristic {
                            detector_id: detector_id.to_string(),
                            matched_signal: matched.matched_signal,
                        },
                        risk: matched.risk,
                        confidence: matched.confidence,
                        category: matched.category,
                        last_modified: modified,
                        description: matched.description,
                        is_excluded_permanently: false,
                        is_favorite: false,
                    };
                    events.send(ScanEvent::CandidateFound(candidate)).await?;
                }
                InternalUpdate::FileHashed {
                    path,
                    size,
                    modified,
                    content_hash,
                } => {
                    stats.files_scanned += 1;
                    stats.bytes_scanned += size;
                    content_hashes
                        .entry(content_hash)
                        .or_default()
                        .push((path, size, modified));

                    if stats.files_scanned.is_multiple_of(PROGRESS_BATCH) {
                        events.send(ScanEvent::Progress(stats.clone())).await?;
                    }
                }
            }

            if cancellation.is_cancelled() {
                cancelled = true;
            }
        }

        walk_handle
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?;

        if cancelled || cancellation.is_cancelled() {
            events
                .send(ScanEvent::Cancelled {
                    at: Utc::now(),
                    partial_stats: stats.clone(),
                })
                .await?;
            return Ok(());
        }

        // Résolution des doublons (Phase 11, docs/adr/0010) : exécutée une fois tous les fichiers
        // éligibles hashés (le parcours est terminé, `walk_handle` a rejoint ci-dessus) — un groupe ne
        // peut être classé "doublon" qu'une fois tous ses membres potentiels connus. La copie conservée
        // est celle dont le chemin trie en premier (choix déterministe, jamais basé sur `mtime` qui peut
        // être manipulé ou peu fiable selon le filesystem) ; elle rejoint `bucket_sizes` exactement comme
        // si elle n'avait jamais été hashée, jamais promue elle-même en candidate — seules les copies
        // redondantes le sont, avec un risque toujours `Manual` (une des deux copies peut être
        // intentionnelle, jamais un nettoyage `Safe`).
        for (content_hash, mut entries) in content_hashes {
            entries.sort_by(|(path_a, ..), (path_b, ..)| path_a.cmp(path_b));
            let mut entries = entries.into_iter();
            let Some((original_path, original_size, _)) = entries.next() else {
                continue;
            };

            if let Some(bucket) = nearest_bucket(&original_path, &resolved_targets, roots) {
                *bucket_sizes.entry(bucket).or_insert(0) += original_size;
            }

            for (duplicate_path, duplicate_size, duplicate_modified) in entries {
                stats.candidates_found += 1;
                stats.reclaimable_bytes += duplicate_size;
                let candidate = CleanupCandidate {
                    id: CandidateId::new(),
                    path: duplicate_path,
                    kind: CandidateKind::File,
                    size: FileSize::bytes(duplicate_size),
                    origin: CandidateOrigin::DuplicateContent {
                        content_hash: content_hash.clone(),
                        duplicate_of: original_path.clone(),
                    },
                    risk: RiskLevel::HighRisk,
                    confidence: Confidence::new(1.0),
                    category: CleanupCategory::DuplicateFile,
                    last_modified: duplicate_modified,
                    description: format!(
                        "Doublon de contenu identique à {}",
                        original_path.display()
                    ),
                    is_excluded_permanently: false,
                    is_favorite: false,
                };
                events.send(ScanEvent::CandidateFound(candidate)).await?;
            }
        }

        for (path, size_bytes) in &bucket_sizes {
            let candidate = if let Some(resolved) = resolved_targets.get(path) {
                CleanupCandidate {
                    id: CandidateId::new(),
                    path: path.clone(),
                    kind: resolved.target.kind,
                    size: FileSize::bytes(*size_bytes),
                    origin: resolved.origin(),
                    risk: resolved.target.risk,
                    confidence: Confidence::new(1.0),
                    category: resolved.target.category,
                    last_modified: SystemTime::now(),
                    description: resolved.target.description.clone(),
                    is_excluded_permanently: false,
                    is_favorite: false,
                }
            } else if known_directory_buckets.contains(path) {
                CleanupCandidate {
                    id: CandidateId::new(),
                    path: path.clone(),
                    kind: CandidateKind::Directory,
                    size: FileSize::bytes(*size_bytes),
                    origin: CandidateOrigin::RawSizeAggregate,
                    risk: RiskLevel::HighRisk,
                    confidence: Confidence::new(0.0),
                    category: CleanupCategory::Other,
                    last_modified: SystemTime::now(),
                    description:
                        "Agrégat brut de taille (pré-classification, aucune règle ne matche)"
                            .to_string(),
                    is_excluded_permanently: false,
                    is_favorite: false,
                }
            } else {
                continue;
            };

            events.send(ScanEvent::CandidateFound(candidate)).await?;
            stats.candidates_found += 1;
            stats.reclaimable_bytes += size_bytes;
        }

        events.send(ScanEvent::Completed(stats)).await?;
        Ok(())
    }

    async fn read_dir_shallow(&self, path: &Path) -> Result<Vec<EntryInfo>, DomainError> {
        let path = path.to_path_buf();
        tokio::task::spawn_blocking(move || read_dir_shallow_sync(&path))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }

    async fn metadata(&self, path: &Path) -> Result<EntryMetadata, DomainError> {
        let path = path.to_path_buf();
        tokio::task::spawn_blocking(move || metadata_sync(&path))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }

    async fn read_sample(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, DomainError> {
        let path = path.to_path_buf();
        tokio::task::spawn_blocking(move || read_sample_sync(&path, max_bytes))
            .await
            .map_err(|error| DomainError::Unexpected(error.to_string()))?
    }
}

/// Cherche le plus proche ancêtre (ou le chemin lui-même, pour une cible de type fichier) reconnu comme
/// cible de règle résolue ; à défaut, retombe sur le bucket brut de premier niveau (Phase 1).
fn nearest_bucket(
    path: &Path,
    resolved_targets: &HashMap<PathBuf, ResolvedTarget>,
    roots: &[PathBuf],
) -> Option<PathBuf> {
    if resolved_targets.contains_key(path) {
        return Some(path.to_path_buf());
    }

    let mut current = path.parent();
    while let Some(dir) = current {
        if resolved_targets.contains_key(dir) {
            return Some(dir.to_path_buf());
        }
        current = dir.parent();
    }

    top_level_bucket(roots, path)
}

#[allow(clippy::too_many_arguments)]
fn run_parallel_walk(
    roots: &[PathBuf],
    rule_set: &Arc<RuleSet>,
    plugin_detector: &Option<Arc<dyn PluginDetectorPort>>,
    follow_symlinks: bool,
    respect_gitignore: bool,
    parallelism: usize,
    cancellation: &CancellationToken,
    tx: &mpsc::Sender<InternalUpdate>,
    enable_checkpointing: bool,
    resume_completed_subpaths: &[PathBuf],
) {
    if !enable_checkpointing {
        run_merged_walk(
            roots,
            rule_set,
            plugin_detector,
            follow_symlinks,
            respect_gitignore,
            parallelism,
            cancellation,
            tx,
        );
        return;
    }

    run_checkpointed_walk(
        roots,
        rule_set,
        plugin_detector,
        follow_symlinks,
        respect_gitignore,
        parallelism,
        cancellation,
        tx,
        resume_completed_subpaths,
    );
}

/// Parcours fusionné historique (Phase 1) : un unique `WalkParallel` sur toutes les racines, work-stealing
/// au grain fichier sur l'ensemble de l'arbre. Chemin par défaut (`enable_checkpointing: false`, jamais
/// modifié depuis la Phase 1) — aucune régression possible sur les baselines déjà mesurés
/// (`perf/baselines/*.json`), puisque ce code n'est plus jamais atteint que par ce même chemin qu'avant.
#[allow(clippy::too_many_arguments)]
fn run_merged_walk(
    roots: &[PathBuf],
    rule_set: &Arc<RuleSet>,
    plugin_detector: &Option<Arc<dyn PluginDetectorPort>>,
    follow_symlinks: bool,
    respect_gitignore: bool,
    parallelism: usize,
    cancellation: &CancellationToken,
    tx: &mpsc::Sender<InternalUpdate>,
) {
    let Some((first_root, remaining_roots)) = roots.split_first() else {
        return;
    };

    let mut builder = WalkBuilder::new(first_root);
    for root in remaining_roots {
        builder.add(root);
    }

    // Le besoin est de tout voir pour décider, pas de respecter les ignores Git par défaut
    // (docs/02-architecture.md §4.2).
    builder
        .follow_links(follow_symlinks)
        .git_ignore(respect_gitignore)
        .git_global(respect_gitignore)
        .git_exclude(respect_gitignore)
        .ignore(respect_gitignore)
        .parents(false)
        .hidden(false)
        .threads(parallelism);

    let roots_owned = Arc::new(roots.to_vec());
    let ecosystem_matcher = Arc::new(EcosystemMatcher::new(rule_set));
    // Sous-arbres déjà reconnus comme cible d'une règle : la descente sémantique (vérification des
    // triggers) s'y arrête, seule la taille continue d'être agrégée (docs/02-architecture.md §4.2).
    let pruned_roots = Arc::new(PrunedRoots::default());
    let walker = builder.build_parallel();

    walker.run(|| {
        make_visitor(
            Arc::clone(&roots_owned),
            Arc::clone(rule_set),
            Arc::clone(&ecosystem_matcher),
            plugin_detector.clone(),
            tx.clone(),
            cancellation.clone(),
            Arc::clone(&pruned_roots),
        )
    });
}

/// Parcours par bucket (Phase 7, opt-in via `ScanOptions.enable_checkpointing`, docs/adr/0008) : chaque
/// sous-dossier de premier niveau obtient son propre `WalkParallel` indépendant, dont le retour garantit
/// sans ambiguïté que ce sous-arbre est intégralement traité. C'est le seul signal que `ignore` puisse
/// honnêtement fournir : son API par callback ne permet pas de savoir "combien d'enfants reste-t-il" sur
/// un parcours fusionné, donc une "heuristique de silence" (checkpointer un bucket après une fenêtre sans
/// nouvelle entrée) risquerait de marquer complet un sous-arbre encore en cours — une omission, interdite
/// par docs/01-risques-cas-limites.md §7.
///
/// Compromis assumé : le work-stealing se fait désormais au grain bucket, pas fichier — un bucket énorme
/// parmi plusieurs petits ne peut plus recruter les threads des buckets déjà finis. Un pool Rayon scopé
/// (pas le pool global) borne le nombre total de threads à `parallelism` (`outer_n` lanes concurrentes de
/// `inner_n` threads chacune) plutôt que de risquer un produit non borné.
#[allow(clippy::too_many_arguments)]
fn run_checkpointed_walk(
    roots: &[PathBuf],
    rule_set: &Arc<RuleSet>,
    plugin_detector: &Option<Arc<dyn PluginDetectorPort>>,
    follow_symlinks: bool,
    respect_gitignore: bool,
    parallelism: usize,
    cancellation: &CancellationToken,
    tx: &mpsc::Sender<InternalUpdate>,
    resume_completed_subpaths: &[PathBuf],
) {
    let already_completed: HashSet<&PathBuf> = resume_completed_subpaths.iter().collect();
    let roots_owned = Arc::new(roots.to_vec());
    let ecosystem_matcher = Arc::new(EcosystemMatcher::new(rule_set));

    // Énumération superficielle (un `read_dir` par racine, pas de récursion) : un fichier isolé à la
    // racine n'a pas de sous-arbre, donc aucune notion de reprise possible — il est simplement retraité à
    // chaque tentative (coût négligeable), cohérent avec le libellé "sous-arbre" du doc 01 §7.
    let mut buckets: Vec<(PathBuf, PathBuf)> = Vec::new();
    for root in roots {
        match std::fs::read_dir(root) {
            Ok(entries) => {
                for entry in entries.filter_map(|entry| entry.ok()) {
                    let path = entry.path();
                    let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);

                    if is_dir {
                        if !already_completed.contains(&path) {
                            buckets.push((root.clone(), path));
                        }
                    } else {
                        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
                        let _ = tx.blocking_send(InternalUpdate::File { path, size });
                    }
                }
            }
            Err(error) => {
                let warning = if error.kind() == std::io::ErrorKind::PermissionDenied {
                    ScanWarning::PermissionDenied { path: root.clone() }
                } else {
                    ScanWarning::IoError {
                        path: root.clone(),
                        message: error.to_string(),
                    }
                };
                let _ = tx.blocking_send(InternalUpdate::Warning(warning));
            }
        }
    }

    if buckets.is_empty() {
        return;
    }

    let outer_n = buckets.len().min(parallelism.max(1));
    let inner_n = (parallelism / outer_n).max(1);

    let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(outer_n).build() else {
        // Construction du pool impossible (ressources système épuisées) : aucun bucket ne peut être
        // traité. Signalé comme une erreur d'E/S plutôt qu'un silence total.
        for (root, _bucket) in &buckets {
            let _ = tx.blocking_send(InternalUpdate::Warning(ScanWarning::IoError {
                path: root.clone(),
                message: "impossible de construire le pool de parcours par bucket".to_string(),
            }));
        }
        return;
    };

    pool.install(|| {
        buckets.into_par_iter().for_each(|(root, bucket)| {
            if cancellation.is_cancelled() {
                return;
            }

            let mut builder = WalkBuilder::new(&bucket);
            builder
                .follow_links(follow_symlinks)
                .git_ignore(respect_gitignore)
                .git_global(respect_gitignore)
                .git_exclude(respect_gitignore)
                .ignore(respect_gitignore)
                .parents(false)
                .hidden(false)
                .threads(inner_n);

            let pruned_roots = Arc::new(PrunedRoots::default());
            let walker = builder.build_parallel();
            walker.run(|| {
                make_visitor(
                    Arc::clone(&roots_owned),
                    Arc::clone(rule_set),
                    Arc::clone(&ecosystem_matcher),
                    plugin_detector.clone(),
                    tx.clone(),
                    cancellation.clone(),
                    Arc::clone(&pruned_roots),
                )
            });

            // Un bucket ne finit qu'atomiquement : s'il n'a pas été coupé par une annulation en cours de
            // route, son sous-arbre entier vient d'être intégralement traité — jamais de reprise partielle
            // à l'intérieur d'un bucket (docs/adr/0008).
            if !cancellation.is_cancelled() {
                let _ = tx.blocking_send(InternalUpdate::BucketCompleted { root, bucket });
            }
        });
    });
}

/// Construit le "visiteur" par thread attendu par `ignore::WalkParallel::run` — factorisé pour être
/// partagé à l'identique entre le parcours fusionné et le parcours par bucket : la classification par
/// entrée (garde-fou de noms interdits, détection de règles/heuristiques, pruning) ne dépend jamais de la
/// façon dont le travail a été scindé en `WalkParallel`, seulement de l'entrée elle-même.
fn make_visitor(
    roots: Arc<Vec<PathBuf>>,
    rule_set: Arc<RuleSet>,
    ecosystem_matcher: Arc<EcosystemMatcher>,
    plugin_detector: Option<Arc<dyn PluginDetectorPort>>,
    tx: mpsc::Sender<InternalUpdate>,
    cancellation: CancellationToken,
    pruned_roots: Arc<PrunedRoots>,
) -> Box<dyn FnMut(Result<ignore::DirEntry, ignore::Error>) -> WalkState + Send> {
    // Construit une fois par thread (docs/05-moteur-regles.md §7 : "compromis assumé"), jamais par
    // fichier.
    let registry = heuristic_detectors::default_registry();

    Box::new(move |entry_result| {
        if cancellation.is_cancelled() {
            return WalkState::Quit;
        }

        match entry_result {
            Ok(entry) => {
                let path = entry.path();

                if let Some(name) = path.file_name() {
                    if rules_engine::is_denied_name(&name.to_string_lossy()) {
                        // Ni proposé en candidat, ni descendu — garde-fou non désactivable
                        // (docs/05-moteur-regles.md §4).
                        return WalkState::Skip;
                    }
                }

                // Un sous-arbre déjà reconnu comme cible d'une règle n'est ni re-vérifié pour ses
                // propres triggers, ni analysé par les détecteurs heuristiques — la descente
                // sémantique s'y arrête, seule la taille continue d'être agrégée
                // (docs/02-architecture.md §4.2-4.3).
                let already_pruned = pruned_roots.contains_ancestor_of(path);

                match entry.file_type() {
                    Some(file_type) if file_type.is_dir() => {
                        let top_level =
                            top_level_bucket(&roots, path).filter(|bucket| bucket == path);
                        let _ = tx.blocking_send(InternalUpdate::Directory { top_level });

                        // Court-circuit : ni règle Tier 1 chargée (ex. bench/outillage) ni détecteur de
                        // plugin Tier 2 configuré ne peut produire aucun match — inutile de payer un
                        // `readdir` supplémentaire par dossier pour le vérifier.
                        let tier1_active = !ecosystem_matcher.is_empty();
                        let tier2_active = plugin_detector.is_some();
                        if !already_pruned && (tier1_active || tier2_active) {
                            check_rules_for_directory(
                                path,
                                &ecosystem_matcher,
                                plugin_detector.as_deref(),
                                &tx,
                                &pruned_roots,
                            );
                        }
                    }
                    Some(file_type) if file_type.is_symlink() => {
                        let _ = tx.blocking_send(InternalUpdate::SymlinkSkipped);
                    }
                    _ => {
                        let meta = entry.metadata().ok();
                        let size = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
                        let modified = meta
                            .and_then(|meta| meta.modified().ok())
                            .unwrap_or_else(SystemTime::now);

                        let heuristic_match = if already_pruned {
                            None
                        } else {
                            detect_heuristic_match(
                                path,
                                size,
                                modified,
                                &rule_set.heuristics,
                                &registry,
                            )
                        };

                        let update = match heuristic_match {
                            Some((detector_id, matched)) => InternalUpdate::HeuristicMatched {
                                path: path.to_path_buf(),
                                size,
                                modified,
                                detector_id,
                                matched,
                            },
                            None => {
                                let content_hash = if already_pruned {
                                    None
                                } else {
                                    duplicate_detection_hash(
                                        path,
                                        size,
                                        &rule_set.heuristics.duplicate_detection,
                                    )
                                };

                                match content_hash {
                                    Some(content_hash) => InternalUpdate::FileHashed {
                                        path: path.to_path_buf(),
                                        size,
                                        modified,
                                        content_hash,
                                    },
                                    None => InternalUpdate::File {
                                        path: path.to_path_buf(),
                                        size,
                                    },
                                }
                            }
                        };
                        let _ = tx.blocking_send(update);
                    }
                }
                WalkState::Continue
            }
            Err(error) => {
                let warning = classify_walk_error(&error);
                let _ = tx.blocking_send(InternalUpdate::Warning(warning));
                WalkState::Continue
            }
        }
    })
}

/// Vérifie les triggers d'écosystème pour un dossier (une passe `readdir` dédiée, indépendante du
/// walker principal) et enregistre toute cible résolue comme racine "prunée" pour le reste du parcours.
/// Le Tier 2 (`plugin_detector`, docs/adr/0009), quand configuré, réutilise la même passe `entries` —
/// aucune I/O supplémentaire pour lui donner ce qu'il lui faut.
fn check_rules_for_directory(
    dir: &Path,
    ecosystem_matcher: &EcosystemMatcher,
    plugin_detector: Option<&dyn PluginDetectorPort>,
    tx: &mpsc::Sender<InternalUpdate>,
    pruned_roots: &PrunedRoots,
) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };

    let entries: Vec<EntryInfo> = read_dir
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            Some(EntryInfo {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: entry.path(),
                kind: classify_file_type(&file_type),
                size: FileSize::ZERO,
                modified: SystemTime::now(),
            })
        })
        .collect();

    for ecosystem_match in ecosystem_matcher.match_directory(dir, &entries) {
        let _ = tx.blocking_send(InternalUpdate::EcosystemDetected {
            root: ecosystem_match.root.clone(),
            ecosystem_id: ecosystem_match.ecosystem_id.clone(),
            trigger_file: ecosystem_match.trigger_file.clone(),
        });

        for target in &ecosystem_match.targets {
            emit_rule_target_matched(
                dir,
                target,
                ResolvedTarget {
                    ecosystem_id: ecosystem_match.ecosystem_id.clone(),
                    trigger_file: ecosystem_match.trigger_file.clone(),
                    target: target.clone(),
                    plugin_id: None,
                },
                tx,
                pruned_roots,
            );
        }
    }

    let Some(plugin_detector) = plugin_detector else {
        return;
    };

    // Une erreur de plugin (trap, sandbox refusée) est déjà journalisée par l'adaptateur lui-même
    // (`wg-plugin-wasm`) — ici, elle ne fait que produire zéro correspondance pour ce dossier, jamais
    // interrompre le reste du scan (docs/adr/0009, jalon mesurable Phase 9).
    let plugin_matches = plugin_detector.detect(dir, &entries).unwrap_or_default();

    for plugin_match in plugin_matches {
        let _ = tx.blocking_send(InternalUpdate::EcosystemDetected {
            root: plugin_match.root.clone(),
            ecosystem_id: plugin_match.ecosystem_id.clone(),
            trigger_file: plugin_match.trigger_file.clone(),
        });

        for target in &plugin_match.targets {
            emit_rule_target_matched(
                dir,
                target,
                ResolvedTarget {
                    ecosystem_id: plugin_match.ecosystem_id.clone(),
                    trigger_file: plugin_match.trigger_file.clone(),
                    target: target.clone(),
                    plugin_id: Some(plugin_match.plugin_id.clone()),
                },
                tx,
                pruned_roots,
            );
        }
    }
}

/// Résout une cible en chemin réel, l'enregistre comme prunée et notifie l'agrégateur — factorisé pour
/// rester identique entre le Tier 1 (règles YAML) et le Tier 2 (plugins WASM, docs/adr/0009), qui ne
/// diffèrent que par la provenance (`ResolvedTarget::plugin_id`), jamais par ce traitement.
fn emit_rule_target_matched(
    dir: &Path,
    target: &CleanupTarget,
    resolved: ResolvedTarget,
    tx: &mpsc::Sender<InternalUpdate>,
    pruned_roots: &PrunedRoots,
) {
    let target_path = dir.join(&target.pattern);
    if !target_path.exists() {
        return;
    }

    pruned_roots.insert(target_path.clone());

    let _ = tx.blocking_send(InternalUpdate::RuleTargetMatched {
        path: target_path,
        resolved,
    });
}

/// Détection heuristique d'un fichier non pruné (docs/02-architecture.md §4.3) : calcule la taille
/// d'échantillon strictement nécessaire (souvent 0, sans aucune I/O), lit cet échantillon en un seul
/// appel si besoin, puis délègue au registre partagé (`detect_first_match`, "premier match gagne").
fn detect_heuristic_match(
    path: &Path,
    size: u64,
    modified: SystemTime,
    thresholds: &wg_domain::rules::HeuristicThresholds,
    registry: &[Box<dyn HeuristicDetector>],
) -> Option<(&'static str, HeuristicMatch)> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let entry = EntryInfo {
        name,
        path: path.to_path_buf(),
        kind: EntryKind::File,
        size: FileSize::bytes(size),
        modified,
    };

    let sample_size = heuristic_detectors::required_sample_size(&entry, thresholds);
    let sample = if sample_size > 0 {
        read_sample_sync(path, sample_size).ok()
    } else {
        None
    };

    heuristic_detectors::detect_first_match(registry, &entry, sample.as_deref(), thresholds)
}

/// Calcule le hash de contenu d'un fichier éligible à la détection de doublons (Phase 11, docs/adr/0010) —
/// `None` si la détection est désactivée, si le fichier est sous le seuil de taille configuré, ou si la
/// lecture échoue (fichier supprimé/verrouillé entre le `stat` et cette lecture, permissions insuffisantes
/// : dégradation silencieuse vers "non hashé", jamais une erreur qui interromprait le reste du scan,
/// cohérent avec le traitement des erreurs de sniffing heuristique ci-dessus).
fn duplicate_detection_hash(
    path: &Path,
    size: u64,
    config: &wg_domain::rules::DuplicateDetectionConfig,
) -> Option<String> {
    if !config.enabled || size < config.min_size_bytes.0 {
        return None;
    }
    hash_file_streaming(path).ok()
}

/// Lit le fichier entier en flux (tampon fixe de 1 Mio, jamais le fichier entier en mémoire — seul
/// détecteur du projet à devoir lire un fichier dans son intégralité, d'où ce soin particulier) et calcule
/// son hash BLAKE3. Le parallélisme vient du parcours lui-même (`ignore::WalkParallel` répartit déjà
/// chaque fichier sur son propre thread de travail Rayon) : pas de parallélisme supplémentaire à
/// l'intérieur d'un seul hash, qui ajouterait de la complexité sans bénéfice mesuré à ce grain.
fn hash_file_streaming(path: &Path) -> std::io::Result<String> {
    let file = std::fs::File::open(path)?;
    let mut reader = std::io::BufReader::with_capacity(1024 * 1024, file);
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(&mut reader)?;
    Ok(hasher.finalize().to_hex().to_string())
}

/// Détermine à quel sous-dossier de premier niveau (sous l'une des racines de scan) appartient un
/// chemin donné. Retourne `None` pour la racine elle-même ou pour un fichier isolé directement à la
/// racine (aucun candidat de dossier ne s'applique dans ce cas).
fn top_level_bucket(roots: &[PathBuf], path: &Path) -> Option<PathBuf> {
    for root in roots {
        if let Ok(relative) = path.strip_prefix(root) {
            return relative
                .components()
                .next()
                .map(|component| root.join(component.as_os_str()));
        }
    }
    None
}

fn read_dir_shallow_sync(path: &Path) -> Result<Vec<EntryInfo>, DomainError> {
    let entries = std::fs::read_dir(path).map_err(|error| io_error(path, error))?;
    let mut result = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|error| io_error(path, error))?;
        let file_type = entry.file_type().map_err(|error| io_error(path, error))?;
        let kind = classify_file_type(&file_type);
        let meta = entry.metadata().ok();
        let size = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
        let modified = meta
            .and_then(|meta| meta.modified().ok())
            .unwrap_or_else(SystemTime::now);

        result.push(EntryInfo {
            name: entry.file_name().to_string_lossy().into_owned(),
            path: entry.path(),
            kind,
            size: FileSize::bytes(size),
            modified,
        });
    }

    Ok(result)
}

fn metadata_sync(path: &Path) -> Result<EntryMetadata, DomainError> {
    let meta = std::fs::symlink_metadata(path).map_err(|error| io_error(path, error))?;
    let kind = classify_file_type(&meta.file_type());
    let modified = meta.modified().unwrap_or_else(|_| SystemTime::now());
    Ok(EntryMetadata {
        kind,
        size: FileSize::bytes(meta.len()),
        modified,
    })
}

fn read_sample_sync(path: &Path, max_bytes: usize) -> Result<Vec<u8>, DomainError> {
    use std::io::Read;

    let mut file = std::fs::File::open(path).map_err(|error| io_error(path, error))?;
    let mut buffer = vec![0u8; max_bytes];
    let read = file
        .read(&mut buffer)
        .map_err(|error| io_error(path, error))?;
    buffer.truncate(read);
    Ok(buffer)
}

fn classify_file_type(file_type: &std::fs::FileType) -> EntryKind {
    if file_type.is_dir() {
        EntryKind::Directory
    } else if file_type.is_symlink() {
        EntryKind::Symlink
    } else {
        EntryKind::File
    }
}

fn io_error(path: &Path, error: std::io::Error) -> DomainError {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => DomainError::PermissionDenied {
            path: path.to_path_buf(),
        },
        std::io::ErrorKind::NotFound => DomainError::PathNotFound {
            path: path.to_path_buf(),
        },
        _ => DomainError::Io {
            path: path.to_path_buf(),
            message: error.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use wg_domain::rules::{
        CleanupTarget as Target, EcosystemDescriptor, EcosystemRule, TriggerFile,
    };

    struct CollectingSink(Mutex<Vec<ScanEvent>>);

    #[async_trait]
    impl ScanEventSink for CollectingSink {
        async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
            self.0.lock().unwrap().push(event);
            Ok(())
        }
    }

    fn nodejs_rule_set() -> RuleSet {
        RuleSet {
            ecosystems: vec![EcosystemRule {
                ecosystem: EcosystemDescriptor {
                    id: "nodejs".into(),
                    name: "Node.js".into(),
                    version: 1,
                },
                triggers: vec![TriggerFile {
                    file: "package.json".into(),
                }],
                targets: vec![Target {
                    id: "node_modules".into(),
                    pattern: "node_modules".into(),
                    kind: CandidateKind::Directory,
                    risk: RiskLevel::Safe,
                    category: CleanupCategory::Dependencies,
                    description: "Dépendances régénérables".into(),
                }],
            }],
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn scans_a_real_temp_directory_without_rules() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(temp.path().join("node_modules/pkg")).unwrap();
        std::fs::write(temp.path().join("node_modules/pkg/index.js"), b"hello").unwrap();
        std::fs::write(temp.path().join("readme.md"), b"# test").unwrap();

        let fs = RealFileSystem::new();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

        fs.scan(
            &[temp.path().to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.0.lock().unwrap();
        let completed = events.iter().find_map(|event| match event {
            ScanEvent::Completed(stats) => Some(stats.clone()),
            _ => None,
        });
        let stats = completed.expect("scan should complete");
        assert_eq!(stats.files_scanned, 2);
        assert!(stats.bytes_scanned > 0);

        let candidate = events.iter().find_map(|event| match event {
            ScanEvent::CandidateFound(candidate) => Some(candidate.clone()),
            _ => None,
        });
        let candidate =
            candidate.expect("node_modules should surface as a raw top-level candidate");
        assert!(matches!(
            candidate.origin,
            CandidateOrigin::RawSizeAggregate
        ));
    }

    #[tokio::test]
    async fn scans_and_classifies_a_recognized_nodejs_project() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::write(temp.path().join("package.json"), b"{}").unwrap();
        std::fs::create_dir_all(temp.path().join("node_modules/pkg")).unwrap();
        std::fs::write(
            temp.path().join("node_modules/pkg/index.js"),
            vec![0u8; 100],
        )
        .unwrap();

        let fs = RealFileSystem::new();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

        fs.scan(
            &[temp.path().to_path_buf()],
            &nodejs_rule_set(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.0.lock().unwrap();

        let detected = events.iter().any(|event| matches!(event, ScanEvent::EcosystemDetected { ecosystem_id, .. } if ecosystem_id == "nodejs"));
        assert!(
            detected,
            "EcosystemDetected must be emitted for the matched project root"
        );

        let candidate = events
            .iter()
            .find_map(|event| match event {
                ScanEvent::CandidateFound(candidate) => Some(candidate.clone()),
                _ => None,
            })
            .expect("node_modules must be classified as an ecosystem-rule candidate");

        assert!(
            matches!(candidate.origin, CandidateOrigin::EcosystemRule { ref ecosystem_id, .. } if ecosystem_id == "nodejs")
        );
        assert_eq!(candidate.risk, RiskLevel::Safe);
        assert_eq!(candidate.size, FileSize::bytes(100));
    }

    #[tokio::test]
    async fn read_dir_shallow_lists_direct_children_only() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(temp.path().join("a/b")).unwrap();
        std::fs::write(temp.path().join("a/file.txt"), b"x").unwrap();

        let fs = RealFileSystem::new();
        let entries = fs.read_dir_shallow(temp.path()).await.unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "a");
    }

    #[tokio::test]
    async fn metadata_reports_file_size() {
        let temp = tempfile::tempdir().expect("tempdir");
        let file_path = temp.path().join("data.bin");
        std::fs::write(&file_path, vec![0u8; 42]).unwrap();

        let fs = RealFileSystem::new();
        let meta = fs.metadata(&file_path).await.unwrap();

        assert_eq!(meta.size, FileSize::bytes(42));
    }

    #[tokio::test]
    async fn cancellation_stops_the_scan_quickly() {
        let temp = tempfile::tempdir().expect("tempdir");
        for i in 0..200 {
            std::fs::write(temp.path().join(format!("file_{i}.txt")), b"x").unwrap();
        }

        let fs = RealFileSystem::new();
        let cancellation = CancellationToken::new();
        cancellation.cancel();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

        fs.scan(
            &[temp.path().to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            cancellation,
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.0.lock().unwrap();
        assert!(events
            .iter()
            .any(|event| matches!(event, ScanEvent::Cancelled { .. })));
    }

    #[tokio::test]
    async fn a_dot_git_directory_is_never_descended_into_nor_proposed() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(temp.path().join(".git/objects")).unwrap();
        std::fs::write(temp.path().join(".git/objects/secret"), b"do-not-touch").unwrap();
        std::fs::write(temp.path().join("readme.md"), b"hello").unwrap();

        let fs = RealFileSystem::new();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

        fs.scan(
            &[temp.path().to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.0.lock().unwrap();
        let stats = events
            .iter()
            .find_map(|event| match event {
                ScanEvent::Completed(stats) => Some(stats.clone()),
                _ => None,
            })
            .expect("scan should complete");

        // Seul readme.md doit être compté ; .git/objects/secret ne doit jamais être visité.
        assert_eq!(stats.files_scanned, 1);
        let candidate_targets_git = events.iter().any(|event| {
            matches!(event, ScanEvent::CandidateFound(candidate) if candidate.path.to_string_lossy().contains(".git"))
        });
        assert!(
            !candidate_targets_git,
            ".git must never be proposed as a candidate"
        );
    }

    #[tokio::test]
    async fn heuristic_detector_finds_a_log_that_is_really_sqlite_on_real_disk() {
        let temp = tempfile::tempdir().expect("tempdir");
        let mut content = b"SQLite format 3\0".to_vec();
        content.extend_from_slice(&[0u8; 64]);
        std::fs::write(temp.path().join("server.log"), &content).unwrap();

        let events = scan_real_dir(temp.path()).await;
        let detector_ids = heuristic_detector_ids(&events);
        assert_eq!(detector_ids, vec!["sqlite".to_string()]);
    }

    #[tokio::test]
    async fn files_no_detector_retains_are_never_sniffed() {
        // Lecture paresseuse (docs/adr/0018) : un ISO renommé `.txt`, de taille ordinaire, n'est candidat
        // à aucun détecteur par extension ou taille — il n'est donc jamais ouvert ni proposé.
        let temp = tempfile::tempdir().expect("tempdir");
        let mut content = vec![0u8; 0x8001];
        content.extend_from_slice(b"CD001");
        std::fs::write(temp.path().join("definitely_not_an_iso.txt"), &content).unwrap();

        let events = scan_real_dir(temp.path()).await;
        assert!(heuristic_detector_ids(&events).is_empty());
    }

    async fn scan_real_dir(root: &Path) -> Vec<ScanEvent> {
        let fs = RealFileSystem::new();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));
        fs.scan(
            &[root.to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();
        let events = sink.0.lock().unwrap().clone();
        events
    }

    fn heuristic_detector_ids(events: &[ScanEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| match event {
                ScanEvent::CandidateFound(CleanupCandidate {
                    origin: CandidateOrigin::Heuristic { detector_id, .. },
                    ..
                }) => Some(detector_id.clone()),
                _ => None,
            })
            .collect()
    }

    #[tokio::test]
    async fn heuristic_detector_classifies_a_real_archive_by_extension() {
        let temp = tempfile::tempdir().expect("tempdir");
        std::fs::write(temp.path().join("backup.zip"), vec![0u8; 128]).unwrap();

        let fs = RealFileSystem::new();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

        fs.scan(
            &[temp.path().to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.0.lock().unwrap();
        let candidate = events
            .iter()
            .find_map(|event| match event {
                ScanEvent::CandidateFound(candidate) => Some(candidate.clone()),
                _ => None,
            })
            .expect("archive must be classified");
        assert!(
            matches!(candidate.origin, CandidateOrigin::Heuristic { ref detector_id, .. } if detector_id == "archive")
        );
    }

    /// Seuil bas volontaire : les fichiers de test sont minuscules, un seuil réaliste (50 Mio par défaut)
    /// ne les rendrait jamais éligibles (docs/adr/0010, jalon Phase 11).
    fn duplicate_detection_rule_set() -> RuleSet {
        let mut rule_set = RuleSet::default();
        rule_set.heuristics.duplicate_detection = wg_domain::rules::DuplicateDetectionConfig {
            enabled: true,
            min_size_bytes: FileSize::bytes(1),
        };
        rule_set
    }

    #[tokio::test]
    async fn identical_content_under_different_names_is_flagged_as_a_manual_duplicate() {
        let temp = tempfile::tempdir().expect("tempdir");
        let content = b"identical payload, different file names".to_vec();
        std::fs::write(temp.path().join("report_final.csv"), &content).unwrap();
        std::fs::write(temp.path().join("report_final_copy.csv"), &content).unwrap();
        std::fs::write(
            temp.path().join("unrelated.csv"),
            b"different content entirely",
        )
        .unwrap();

        let fs = RealFileSystem::new();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

        fs.scan(
            &[temp.path().to_path_buf()],
            &duplicate_detection_rule_set(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.0.lock().unwrap();
        let duplicate_candidates: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                ScanEvent::CandidateFound(candidate)
                    if matches!(candidate.origin, CandidateOrigin::DuplicateContent { .. }) =>
                {
                    Some(candidate.clone())
                }
                _ => None,
            })
            .collect();

        assert_eq!(
            duplicate_candidates.len(),
            1,
            "exactly one of the two identical files must be flagged, never both, never zero"
        );
        let duplicate = &duplicate_candidates[0];
        assert_eq!(
            duplicate.risk,
            RiskLevel::HighRisk,
            "never Safe (docs/adr/0010)"
        );
        assert_eq!(duplicate.category, CleanupCategory::DuplicateFile);
        assert_eq!(
            duplicate.path,
            temp.path().join("report_final_copy.csv"),
            "the alphabetically later path is the one flagged, the earlier one is kept"
        );
        assert!(matches!(
            &duplicate.origin,
            CandidateOrigin::DuplicateContent { duplicate_of, .. }
                if *duplicate_of == temp.path().join("report_final.csv")
        ));
    }

    #[tokio::test]
    async fn duplicate_detection_is_inert_when_disabled() {
        let temp = tempfile::tempdir().expect("tempdir");
        let content = b"identical payload".to_vec();
        std::fs::write(temp.path().join("a.bin"), &content).unwrap();
        std::fs::write(temp.path().join("b.bin"), &content).unwrap();

        let fs = RealFileSystem::new();
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

        fs.scan(
            &[temp.path().to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.0.lock().unwrap();
        let any_duplicate = events.iter().any(|event| {
            matches!(
                event,
                ScanEvent::CandidateFound(candidate)
                    if matches!(candidate.origin, CandidateOrigin::DuplicateContent { .. })
            )
        });
        assert!(
            !any_duplicate,
            "disabled by default: identical files must not be flagged without opt-in"
        );
    }
}
