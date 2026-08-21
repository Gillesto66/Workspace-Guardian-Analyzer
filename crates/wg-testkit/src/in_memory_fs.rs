//! `InMemoryFileSystem` : double de test de `FileSystemPort`/`TrashPort` (docs/02-architecture.md §4.6).
//! Simule un arbre de fichiers arbitrairement grand sans toucher au disque, avec une latence
//! artificielle configurable par appel — utilisé par les tests unitaires de `wg-application`, les tests
//! de parité de `wg-infra-fs`, et `xtask bench-scan` pour les presets `medium`/`large`/`xlarge`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use chrono::Utc;
use wg_domain::entities::{CandidateKind, CandidateOrigin, CleanupCandidate, CleanupCategory};
use wg_domain::entities::{
    EntryInfo, EntryKind, EntryMetadata, ScanCheckpoint, ScanOptions, ScanStats,
};
use wg_domain::events::{ScanEvent, ScanWarning};
use wg_domain::ports::{FileSystemPort, ScanEventSink, TrashPort, TrashReceipt};
use wg_domain::rules::{CleanupTarget, HeuristicThresholds, RuleSet};
use wg_domain::services::heuristic_detectors::{self, HeuristicDetector, HeuristicMatch};
use wg_domain::services::rules_engine;
use wg_domain::value_objects::{CandidateId, Confidence, FileSize, RiskLevel, ScanSessionId};
use wg_domain::{CancellationToken, DomainError};

#[derive(Debug, Clone)]
enum Node {
    Directory {
        children: Vec<PathBuf>,
    },
    /// `content` alimente le sniffing de magic bytes des détecteurs heuristiques (Phase 3) quand fourni
    /// explicitement par un test (`insert_file_with_content`) ; sinon `read_sample` retombe sur un
    /// tampon de zéros de la taille demandée, comme avant la Phase 3.
    File {
        size: u64,
        modified: SystemTime,
        content: Option<Vec<u8>>,
    },
    Symlink {
        target: PathBuf,
    },
}

#[derive(Default)]
struct State {
    nodes: HashMap<PathBuf, Node>,
    denied: HashSet<PathBuf>,
    removed: HashSet<PathBuf>,
}

/// Combien d'entrées traitées entre deux émissions de `ScanEvent::Progress`.
const PROGRESS_BATCH: u64 = 4096;

pub struct InMemoryFileSystem {
    state: Mutex<State>,
    latency: Option<Duration>,
}

impl Default for InMemoryFileSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryFileSystem {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State::default()),
            latency: None,
        }
    }

    /// Injecte une latence artificielle avant chaque opération, pour valider la concurrence et les
    /// bornes mémoire du moteur indépendamment de la vitesse d'un disque réel (docs/07 §4.2).
    pub fn with_latency(mut self, latency: Duration) -> Self {
        self.latency = Some(latency);
        self
    }

    pub fn insert_dir(&self, path: impl AsRef<Path>) -> &Self {
        let path = path.as_ref();
        let mut state = self.state.lock().expect("in-memory fs mutex poisoned");
        ensure_path(&mut state.nodes, path);
        self
    }

    pub fn insert_file(&self, path: impl AsRef<Path>, size: u64) -> &Self {
        self.insert_file_full(path, size, SystemTime::now(), None)
    }

    /// Insère un fichier avec un âge donné (docs/05-moteur-regles.md §7 : détecteur `old_log`) —
    /// `SystemTime::now() - age` peut légitimement être avant `UNIX_EPOCH` sur certaines plateformes pour
    /// un `age` extrême ; non pertinent aux échelles de test utilisées ici (quelques dizaines de jours).
    pub fn insert_file_with_age(&self, path: impl AsRef<Path>, size: u64, age: Duration) -> &Self {
        self.insert_file_full(path, size, SystemTime::now() - age, None)
    }

    /// Insère un fichier avec un contenu explicite, pour tester le sniffing de magic bytes (`sqlite`,
    /// `iso_image`, `sql_dump`) sans toucher au disque.
    pub fn insert_file_with_content(&self, path: impl AsRef<Path>, content: Vec<u8>) -> &Self {
        let size = content.len() as u64;
        self.insert_file_full(path, size, SystemTime::now(), Some(content))
    }

    fn insert_file_full(
        &self,
        path: impl AsRef<Path>,
        size: u64,
        modified: SystemTime,
        content: Option<Vec<u8>>,
    ) -> &Self {
        let path = path.as_ref();
        let mut state = self.state.lock().expect("in-memory fs mutex poisoned");
        link_into_parent(&mut state.nodes, path);
        state.nodes.insert(
            path.to_path_buf(),
            Node::File {
                size,
                modified,
                content,
            },
        );
        self
    }

    pub fn insert_symlink(&self, path: impl AsRef<Path>, target: impl AsRef<Path>) -> &Self {
        let path = path.as_ref();
        let mut state = self.state.lock().expect("in-memory fs mutex poisoned");
        link_into_parent(&mut state.nodes, path);
        state.nodes.insert(
            path.to_path_buf(),
            Node::Symlink {
                target: target.as_ref().to_path_buf(),
            },
        );
        self
    }

    /// Marque un chemin comme inaccessible : `scan` le signale via `ScanWarning::PermissionDenied` et
    /// ne descend pas dedans, sans jamais interrompre le reste du scan (docs/01 §2). Utile pour tester
    /// ce comportement de façon portable, sans dépendre d'ACL réelles spécifiques à l'OS.
    pub fn mark_permission_denied(&self, path: impl AsRef<Path>) -> &Self {
        self.state
            .lock()
            .expect("in-memory fs mutex poisoned")
            .denied
            .insert(path.as_ref().to_path_buf());
        self
    }

    async fn maybe_sleep(&self) {
        if let Some(latency) = self.latency {
            tokio::time::sleep(latency).await;
        }
    }
}

fn ensure_path(nodes: &mut HashMap<PathBuf, Node>, path: &Path) {
    let mut ancestors: Vec<PathBuf> = path
        .ancestors()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .collect();
    ancestors.reverse();

    for index in 0..ancestors.len() {
        let ancestor = ancestors[index].clone();
        nodes
            .entry(ancestor.clone())
            .or_insert_with(|| Node::Directory {
                children: Vec::new(),
            });
        if index > 0 {
            let parent = ancestors[index - 1].clone();
            if let Some(Node::Directory { children }) = nodes.get_mut(&parent) {
                if !children.contains(&ancestor) {
                    children.push(ancestor);
                }
            }
        }
    }
}

fn link_into_parent(nodes: &mut HashMap<PathBuf, Node>, path: &Path) {
    if let Some(parent) = path.parent() {
        ensure_path(nodes, parent);
        if let Some(Node::Directory { children }) = nodes.get_mut(parent) {
            if !children.contains(&path.to_path_buf()) {
                children.push(path.to_path_buf());
            }
        }
    }
}

/// Métadonnées d'une cible de règle résolue, suffisantes pour construire un `CleanupCandidate` classifié
/// une fois sa taille agrégée connue (miroir de `wg-infra-fs::walk_parallel_fs::ResolvedTarget`).
#[derive(Clone)]
struct ResolvedTarget {
    ecosystem_id: String,
    trigger_file: PathBuf,
    target: CleanupTarget,
}

struct WalkAccumulator {
    stats: ScanStats,
    known_directory_buckets: HashSet<PathBuf>,
    resolved_targets: HashMap<PathBuf, ResolvedTarget>,
    bucket_sizes: HashMap<PathBuf, u64>,
    /// Groupé par hash de contenu (Phase 11, docs/adr/0010) : un groupe de longueur 1 n'est pas un
    /// doublon, résolu seulement une fois le parcours terminé — le bucket est capturé au moment du hash
    /// (via le paramètre `top_level_bucket` déjà porté par la récursion), contrairement à
    /// `RealFileSystem` qui le recalcule en fin de parcours via une fonction pure (`nearest_bucket`) sans
    /// équivalent direct ici.
    content_hashes: HashMap<String, Vec<(PathBuf, u64, SystemTime, PathBuf)>>,
}

#[async_trait]
impl FileSystemPort for InMemoryFileSystem {
    async fn scan(
        &self,
        roots: &[PathBuf],
        rule_set: &RuleSet,
        options: &ScanOptions,
        cancellation: CancellationToken,
        events: Arc<dyn ScanEventSink>,
    ) -> Result<(), DomainError> {
        self.maybe_sleep().await;

        events
            .send(ScanEvent::Started {
                session_id: ScanSessionId::new(),
                roots: roots.to_vec(),
            })
            .await?;

        let mut accumulator = WalkAccumulator {
            stats: ScanStats::default(),
            known_directory_buckets: HashSet::new(),
            resolved_targets: HashMap::new(),
            bucket_sizes: HashMap::new(),
            content_hashes: HashMap::new(),
        };
        let mut cancelled = false;
        let registry = heuristic_detectors::default_registry();

        for root in roots {
            if cancelled {
                break;
            }
            let root_children = {
                let state = self.state.lock().expect("in-memory fs mutex poisoned");
                match state.nodes.get(root) {
                    Some(Node::Directory { children }) => {
                        // La racine elle-même compte comme un répertoire visité, tout comme
                        // `RealFileSystem` (dont le walker visite l'entrée de profondeur 0) —
                        // nécessaire pour que les deux adaptateurs restent substituables (ADR 0005).
                        accumulator.stats.directories_scanned += 1;
                        children.clone()
                    }
                    _ => Vec::new(),
                }
            };

            // Reprise (Phase 7, docs/01-risques-cas-limites.md §7) : un sous-arbre de premier niveau déjà
            // marqué complet lors d'une tentative précédente n'est ni revisité, ni re-proposé en règle —
            // grain de reprise = bucket entier, jamais partiel (docs/adr/0008).
            let already_completed: HashSet<&PathBuf> =
                options.resume_completed_subpaths.iter().collect();
            let root_children: Vec<PathBuf> = root_children
                .into_iter()
                .filter(|child| !already_completed.contains(child))
                .collect();

            // Court-circuit : un `RuleSet` vide (aucune règle chargée, ex. bench/outillage) ne peut
            // produire aucun match — inutile de reconstruire la liste d'entrées pour le vérifier.
            if !rule_set.ecosystems.is_empty() {
                self.check_rules_for_directory(
                    root,
                    &root_children,
                    rule_set,
                    &mut accumulator,
                    &events,
                )
                .await?;
            }

            for child in &root_children {
                if cancellation.is_cancelled() {
                    cancelled = true;
                    break;
                }
                let is_directory = {
                    let state = self.state.lock().expect("in-memory fs mutex poisoned");
                    matches!(state.nodes.get(child), Some(Node::Directory { .. }))
                };
                // Seuls les sous-dossiers de premier niveau deviennent des candidats bruts de repli
                // (Phase 1) — un fichier isolé directement à la racine n'en est pas un.
                if is_directory {
                    accumulator.known_directory_buckets.insert(child.clone());
                }

                let already_pruned = accumulator.resolved_targets.contains_key(child);
                self.walk_recursive(
                    child,
                    child,
                    rule_set,
                    options,
                    &cancellation,
                    &events,
                    already_pruned,
                    &registry,
                    &mut accumulator,
                    &mut cancelled,
                )
                .await?;

                // Un bucket ne finit qu'atomiquement : s'il n'a pas été coupé par une annulation en
                // cours de route, son sous-arbre entier vient d'être intégralement traité — signal de
                // complétion sans ambiguïté (docs/adr/0008), le seul qu'`InMemoryFileSystem` comme
                // `RealFileSystem` puissent honnêtement donner.
                if is_directory && !cancelled && options.enable_checkpointing {
                    events
                        .send(ScanEvent::Checkpoint(ScanCheckpoint {
                            root: root.clone(),
                            completed_subpaths: vec![child.clone()],
                            saved_at: Utc::now(),
                        }))
                        .await?;
                }
            }
        }

        if cancelled || cancellation.is_cancelled() {
            events
                .send(ScanEvent::Cancelled {
                    at: Utc::now(),
                    partial_stats: accumulator.stats.clone(),
                })
                .await?;
            return Ok(());
        }

        // Résolution des doublons (Phase 11, docs/adr/0010) — miroir de `RealFileSystem::scan` : la copie
        // conservée (chemin trié en premier, choix déterministe) rejoint `bucket_sizes` comme un fichier
        // ordinaire ; seules les copies redondantes deviennent des candidates, toujours risque `Manual`.
        for (content_hash, mut entries) in accumulator.content_hashes.drain() {
            entries.sort_by(|(path_a, ..), (path_b, ..)| path_a.cmp(path_b));
            let mut entries = entries.into_iter();
            let Some((original_path, original_size, _, original_bucket)) = entries.next() else {
                continue;
            };

            *accumulator.bucket_sizes.entry(original_bucket).or_insert(0) += original_size;

            for (duplicate_path, duplicate_size, duplicate_modified, _bucket) in entries {
                accumulator.stats.candidates_found += 1;
                accumulator.stats.reclaimable_bytes += duplicate_size;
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

        for (path, size_bytes) in &accumulator.bucket_sizes {
            let candidate = if let Some(resolved) = accumulator.resolved_targets.get(path) {
                CleanupCandidate {
                    id: CandidateId::new(),
                    path: path.clone(),
                    kind: resolved.target.kind,
                    size: FileSize::bytes(*size_bytes),
                    origin: CandidateOrigin::EcosystemRule {
                        ecosystem_id: resolved.ecosystem_id.clone(),
                        trigger_file: resolved.trigger_file.clone(),
                        rule_target_id: resolved.target.id.clone(),
                    },
                    risk: resolved.target.risk,
                    confidence: Confidence::new(1.0),
                    category: resolved.target.category,
                    last_modified: SystemTime::now(),
                    description: resolved.target.description.clone(),
                    is_excluded_permanently: false,
                    is_favorite: false,
                }
            } else if accumulator.known_directory_buckets.contains(path) {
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
            accumulator.stats.candidates_found += 1;
            accumulator.stats.reclaimable_bytes += size_bytes;
        }

        events
            .send(ScanEvent::Completed(accumulator.stats.clone()))
            .await?;
        Ok(())
    }

    async fn read_dir_shallow(&self, path: &Path) -> Result<Vec<EntryInfo>, DomainError> {
        self.maybe_sleep().await;
        let state = self.state.lock().expect("in-memory fs mutex poisoned");
        match state.nodes.get(path) {
            Some(Node::Directory { children }) => Ok(children
                .iter()
                .filter_map(|child| {
                    let name = child.file_name()?.to_string_lossy().to_string();
                    let (kind, size, modified) = describe(&state.nodes, child);
                    Some(EntryInfo {
                        name,
                        path: child.clone(),
                        kind,
                        size,
                        modified,
                    })
                })
                .collect()),
            Some(_) => Err(DomainError::PathNotFound {
                path: path.to_path_buf(),
            }),
            None => Err(DomainError::PathNotFound {
                path: path.to_path_buf(),
            }),
        }
    }

    async fn metadata(&self, path: &Path) -> Result<EntryMetadata, DomainError> {
        self.maybe_sleep().await;
        let state = self.state.lock().expect("in-memory fs mutex poisoned");
        if !state.nodes.contains_key(path) {
            return Err(DomainError::PathNotFound {
                path: path.to_path_buf(),
            });
        }
        let (kind, size, modified) = describe(&state.nodes, path);
        Ok(EntryMetadata {
            kind,
            size,
            modified,
        })
    }

    async fn read_sample(&self, path: &Path, max_bytes: usize) -> Result<Vec<u8>, DomainError> {
        self.maybe_sleep().await;
        let state = self.state.lock().expect("in-memory fs mutex poisoned");
        match state.nodes.get(path) {
            Some(Node::File {
                content: Some(content),
                ..
            }) => Ok(content.iter().copied().take(max_bytes).collect()),
            Some(Node::File { size, .. }) => {
                let len = (*size as usize).min(max_bytes);
                Ok(vec![0u8; len])
            }
            Some(_) => Ok(Vec::new()),
            None => Err(DomainError::PathNotFound {
                path: path.to_path_buf(),
            }),
        }
    }
}

impl InMemoryFileSystem {
    /// Vérifie les triggers d'écosystème pour un dossier et enregistre toute cible résolue (existant
    /// réellement parmi ses enfants) comme racine "prunée" pour le reste du parcours — miroir de
    /// `wg-infra-fs::walk_parallel_fs::check_rules_for_directory`, sans I/O supplémentaire ici puisque
    /// `children` est déjà connu en mémoire.
    async fn check_rules_for_directory(
        &self,
        dir: &Path,
        children: &[PathBuf],
        rule_set: &RuleSet,
        accumulator: &mut WalkAccumulator,
        events: &Arc<dyn ScanEventSink>,
    ) -> Result<(), DomainError> {
        let entries: Vec<EntryInfo> = {
            let state = self.state.lock().expect("in-memory fs mutex poisoned");
            children
                .iter()
                .filter_map(|child| {
                    let name = child.file_name()?.to_string_lossy().to_string();
                    let (kind, _, _) = describe(&state.nodes, child);
                    Some(EntryInfo {
                        name,
                        path: child.clone(),
                        kind,
                        size: FileSize::ZERO,
                        modified: SystemTime::now(),
                    })
                })
                .collect()
        };

        for ecosystem_match in rules_engine::match_directory(dir, &entries, rule_set) {
            events
                .send(ScanEvent::EcosystemDetected {
                    root: ecosystem_match.root.clone(),
                    ecosystem_id: ecosystem_match.ecosystem_id.clone(),
                    trigger_file: ecosystem_match.trigger_file.clone(),
                })
                .await?;

            for target in &ecosystem_match.targets {
                let target_path = dir.join(&target.pattern);
                let exists = {
                    let state = self.state.lock().expect("in-memory fs mutex poisoned");
                    state.nodes.contains_key(&target_path)
                };
                if !exists {
                    continue;
                }

                accumulator
                    .resolved_targets
                    .entry(target_path.clone())
                    .and_modify(|existing| {
                        existing.target.risk = existing.target.risk.most_restrictive(target.risk);
                    })
                    .or_insert(ResolvedTarget {
                        ecosystem_id: ecosystem_match.ecosystem_id.clone(),
                        trigger_file: ecosystem_match.trigger_file.clone(),
                        target: target.clone(),
                    });
                accumulator.bucket_sizes.entry(target_path).or_insert(0);
            }
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_recursive<'a>(
        &'a self,
        path: &'a Path,
        top_level_bucket: &'a Path,
        rule_set: &'a RuleSet,
        options: &'a ScanOptions,
        cancellation: &'a CancellationToken,
        events: &'a Arc<dyn ScanEventSink>,
        pruned: bool,
        registry: &'a [Box<dyn HeuristicDetector>],
        accumulator: &'a mut WalkAccumulator,
        cancelled: &'a mut bool,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), DomainError>> + Send + 'a>>
    {
        Box::pin(async move {
            if cancellation.is_cancelled() {
                *cancelled = true;
                return Ok(());
            }

            // Une entrée = un `readdir`/`stat` équivalent (docs/01-risques-cas-limites.md §3) : contrairement
            // aux méthodes de `FileSystemPort` ci-dessus (une latence par appel de port), ici la latence
            // s'applique par entrée visitée, seule façon honnête de simuler un système de fichiers réseau
            // sur un parcours complet (docs/07-tests-acceptation.md §4.2).
            self.maybe_sleep().await;

            if let Some(name) = path.file_name() {
                if rules_engine::is_denied_name(&name.to_string_lossy()) {
                    // Ni proposé en candidat, ni descendu — garde-fou non désactivable
                    // (docs/05-moteur-regles.md §4).
                    return Ok(());
                }
            }

            let (is_denied, node) = {
                let state = self.state.lock().expect("in-memory fs mutex poisoned");
                (state.denied.contains(path), state.nodes.get(path).cloned())
            };

            if is_denied {
                accumulator.stats.permission_denied += 1;
                events
                    .send(ScanEvent::Warning(ScanWarning::PermissionDenied {
                        path: path.to_path_buf(),
                    }))
                    .await?;
                return Ok(());
            }

            match node {
                Some(Node::File { size, modified, .. }) => {
                    accumulator.stats.files_scanned += 1;
                    accumulator.stats.bytes_scanned += size;

                    // Comme pour les règles d'écosystème, les fichiers déjà prunés (sous une cible
                    // reconnue) ne sont pas analysés par les détecteurs heuristiques
                    // (docs/02-architecture.md §4.3).
                    let heuristic_match = if pruned {
                        None
                    } else {
                        self.detect_heuristic_match(
                            path,
                            size,
                            modified,
                            &rule_set.heuristics,
                            registry,
                        )
                    };

                    match heuristic_match {
                        Some((detector_id, matched)) => {
                            accumulator.stats.candidates_found += 1;
                            accumulator.stats.reclaimable_bytes += size;
                            let candidate = CleanupCandidate {
                                id: CandidateId::new(),
                                path: path.to_path_buf(),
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
                        None => {
                            let bucket =
                                nearest_resolved_ancestor(path, &accumulator.resolved_targets)
                                    .unwrap_or_else(|| top_level_bucket.to_path_buf());

                            let content_hash = if pruned {
                                None
                            } else {
                                self.duplicate_detection_hash(
                                    path,
                                    size,
                                    &rule_set.heuristics.duplicate_detection,
                                )
                            };

                            match content_hash {
                                Some(content_hash) => {
                                    accumulator
                                        .content_hashes
                                        .entry(content_hash)
                                        .or_default()
                                        .push((path.to_path_buf(), size, modified, bucket));
                                }
                                None => {
                                    *accumulator.bucket_sizes.entry(bucket).or_insert(0) += size;
                                }
                            }
                        }
                    }
                }
                Some(Node::Directory { children }) => {
                    accumulator.stats.directories_scanned += 1;
                    if accumulator
                        .stats
                        .files_scanned
                        .is_multiple_of(PROGRESS_BATCH)
                    {
                        events
                            .send(ScanEvent::Progress(accumulator.stats.clone()))
                            .await?;
                    }

                    if !pruned && !rule_set.ecosystems.is_empty() {
                        self.check_rules_for_directory(
                            path,
                            &children,
                            rule_set,
                            accumulator,
                            events,
                        )
                        .await?;
                    }

                    for child in &children {
                        let child_pruned =
                            pruned || accumulator.resolved_targets.contains_key(child);
                        self.walk_recursive(
                            child,
                            top_level_bucket,
                            rule_set,
                            options,
                            cancellation,
                            events,
                            child_pruned,
                            registry,
                            accumulator,
                            cancelled,
                        )
                        .await?;
                        if *cancelled {
                            return Ok(());
                        }
                    }
                }
                Some(Node::Symlink { target }) => {
                    accumulator.stats.symlinks_skipped += 1;
                    if options.follow_symlinks {
                        self.walk_recursive(
                            &target,
                            top_level_bucket,
                            rule_set,
                            options,
                            cancellation,
                            events,
                            pruned,
                            registry,
                            accumulator,
                            cancelled,
                        )
                        .await?;
                    }
                }
                None => {
                    accumulator.stats.errors += 1;
                }
            }

            Ok(())
        })
    }

    /// Détection heuristique d'un fichier non pruné (docs/02-architecture.md §4.3) : reconstruit
    /// l'échantillon en tranchant le `content` explicite du nœud si présent, sinon un tampon de zéros
    /// (comme `read_sample`) — aucune I/O réelle, tout est déjà en mémoire.
    fn detect_heuristic_match(
        &self,
        path: &Path,
        size: u64,
        modified: SystemTime,
        thresholds: &HeuristicThresholds,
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
        let sample: Option<Vec<u8>> = if sample_size > 0 {
            let state = self.state.lock().expect("in-memory fs mutex poisoned");
            match state.nodes.get(path) {
                Some(Node::File {
                    content: Some(content),
                    ..
                }) => Some(content.iter().copied().take(sample_size).collect()),
                Some(Node::File { .. }) => Some(vec![0u8; sample_size]),
                _ => None,
            }
        } else {
            None
        };

        heuristic_detectors::detect_first_match(registry, &entry, sample.as_deref(), thresholds)
    }

    /// Miroir en mémoire de `wg-infra-fs::walk_parallel_fs::duplicate_detection_hash` (Phase 11,
    /// docs/adr/0010) — aucune I/O réelle, le contenu explicite du nœud est hashé tel quel. Un nœud sans
    /// contenu explicite (la grande majorité des fixtures synthétiques, `xtask bench-scan` compris)
    /// simule un tampon de zéros de la taille du fichier (comme `read_sample`) — mais SANS jamais
    /// matérialiser ce tampon : `xtask bench-scan --preset medium --dedup-min-size-mb 1` a mesuré un
    /// premier essai à 425 s (contre ~5.6 s sans déduplication) en allouant réellement `vec![0u8; size]`
    /// par fichier éligible avant de le hasher (perf/README.md). Deux fichiers implicitement-zéro de même
    /// taille sont bien byte-identiques (un vrai doublon), donc une clé dérivée de la seule taille
    /// (`format!("implicit-zero-content:{size}")`) est un remplacement correct et immédiat du hash réel
    /// pour ce cas précis, sans jamais payer le coût d'allocation/hachage d'un tampon qui n'a par
    /// construction aucun contenu réel à protéger.
    fn duplicate_detection_hash(
        &self,
        path: &Path,
        size: u64,
        config: &wg_domain::rules::DuplicateDetectionConfig,
    ) -> Option<String> {
        if !config.enabled || size < config.min_size_bytes.0 {
            return None;
        }

        let state = self.state.lock().expect("in-memory fs mutex poisoned");
        match state.nodes.get(path) {
            Some(Node::File {
                content: Some(content),
                ..
            }) => Some(blake3::hash(content).to_hex().to_string()),
            Some(Node::File { .. }) => Some(format!("implicit-zero-content:{size}")),
            _ => None,
        }
    }
}

/// Cherche le plus proche ancêtre (ou le chemin lui-même, pour une cible de type fichier) reconnu comme
/// cible de règle résolue.
fn nearest_resolved_ancestor(
    path: &Path,
    resolved_targets: &HashMap<PathBuf, ResolvedTarget>,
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

    None
}

fn describe(nodes: &HashMap<PathBuf, Node>, path: &Path) -> (EntryKind, FileSize, SystemTime) {
    match nodes.get(path) {
        Some(Node::Directory { .. }) => (EntryKind::Directory, FileSize::ZERO, SystemTime::now()),
        Some(Node::File { size, modified, .. }) => {
            (EntryKind::File, FileSize::bytes(*size), *modified)
        }
        Some(Node::Symlink { .. }) => (EntryKind::Symlink, FileSize::ZERO, SystemTime::now()),
        None => (EntryKind::File, FileSize::ZERO, SystemTime::now()),
    }
}

#[async_trait]
impl TrashPort for InMemoryFileSystem {
    fn is_available_for(&self, _path: &Path) -> bool {
        true
    }

    async fn move_to_trash(&self, paths: &[PathBuf]) -> Result<TrashReceipt, DomainError> {
        self.maybe_sleep().await;
        let mut state = self.state.lock().expect("in-memory fs mutex poisoned");
        for path in paths {
            state.removed.insert(path.clone());
        }
        Ok(TrashReceipt {
            moved_paths: paths.to_vec(),
            moved_at: Utc::now(),
        })
    }

    async fn delete_permanently(&self, paths: &[PathBuf]) -> Result<(), DomainError> {
        self.maybe_sleep().await;
        let mut state = self.state.lock().expect("in-memory fs mutex poisoned");
        for path in paths {
            state.nodes.remove(path);
            state.removed.insert(path.clone());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingSink(AtomicUsize, Mutex<Vec<ScanEvent>>);

    #[async_trait]
    impl ScanEventSink for CountingSink {
        async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            self.1.lock().unwrap().push(event);
            Ok(())
        }
    }

    #[tokio::test]
    async fn scan_reports_files_and_directories() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/a/file1.txt", 100);
        fs.insert_file("root/a/file2.txt", 200);
        fs.insert_file("root/b/file3.txt", 300);

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let completed = events.iter().find_map(|e| match e {
            ScanEvent::Completed(stats) => Some(stats.clone()),
            _ => None,
        });
        let stats = completed.expect("scan should complete");
        assert_eq!(stats.files_scanned, 3);
        assert_eq!(stats.bytes_scanned, 600);
    }

    #[tokio::test]
    async fn permission_denied_path_is_skipped_without_aborting_scan() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/ok/file.txt", 10);
        fs.insert_dir("root/denied");
        fs.insert_file("root/denied/secret.txt", 999);
        fs.mark_permission_denied("root/denied");

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let warned = events
            .iter()
            .any(|e| matches!(e, ScanEvent::Warning(ScanWarning::PermissionDenied { .. })));
        let completed = events.iter().any(|e| matches!(e, ScanEvent::Completed(_)));
        assert!(warned);
        assert!(completed);
    }

    #[tokio::test]
    async fn cancellation_stops_the_walk() {
        let fs = InMemoryFileSystem::new();
        for i in 0..50 {
            fs.insert_file(format!("root/dir/file{i}.txt"), 1);
        }

        let cancellation = CancellationToken::new();
        cancellation.cancel();

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            cancellation,
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        assert!(events
            .iter()
            .any(|e| matches!(e, ScanEvent::Cancelled { .. })));
    }

    fn nodejs_rule_set() -> RuleSet {
        use wg_domain::rules::{EcosystemDescriptor, EcosystemRule, TriggerFile};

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
                targets: vec![CleanupTarget {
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
    async fn recognized_ecosystem_produces_a_classified_candidate() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/package.json", 2);
        fs.insert_file("root/node_modules/pkg/index.js", 100);

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &nodejs_rule_set(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let detected = events.iter().any(
            |e| matches!(e, ScanEvent::EcosystemDetected { ecosystem_id, .. } if ecosystem_id == "nodejs"),
        );
        assert!(detected);

        let candidate = events
            .iter()
            .find_map(|e| match e {
                ScanEvent::CandidateFound(candidate) => Some(candidate.clone()),
                _ => None,
            })
            .expect("node_modules must be classified");
        assert!(
            matches!(candidate.origin, CandidateOrigin::EcosystemRule { ref ecosystem_id, .. } if ecosystem_id == "nodejs")
        );
        assert_eq!(candidate.risk, RiskLevel::Safe);
        assert_eq!(candidate.size, FileSize::bytes(100));
    }

    #[tokio::test]
    async fn a_dot_git_directory_is_never_descended_into_nor_proposed() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/.git/objects/secret", 12345);
        fs.insert_file("root/readme.md", 5);

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let stats = events
            .iter()
            .find_map(|e| match e {
                ScanEvent::Completed(stats) => Some(stats.clone()),
                _ => None,
            })
            .expect("scan should complete");
        assert_eq!(
            stats.files_scanned, 1,
            "only readme.md should be counted, never .git/objects/secret"
        );
    }

    #[tokio::test]
    async fn heuristic_detector_classifies_an_archive_by_extension() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/backup.zip", 1024);

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let candidate = events
            .iter()
            .find_map(|e| match e {
                ScanEvent::CandidateFound(candidate) => Some(candidate.clone()),
                _ => None,
            })
            .expect("archive must be classified");
        assert!(
            matches!(candidate.origin, CandidateOrigin::Heuristic { ref detector_id, .. } if detector_id == "archive")
        );
    }

    #[tokio::test]
    async fn heuristic_detector_catches_a_log_file_that_is_really_a_sqlite_database() {
        // Piège explicite (docs/06-roadmap.md Phase 3) : la magie des octets l'emporte sur l'extension.
        let mut content = b"SQLite format 3\0".to_vec();
        content.extend_from_slice(&[0u8; 64]);

        let fs = InMemoryFileSystem::new();
        fs.insert_file_with_content("root/server.log", content);

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let candidate = events
            .iter()
            .find_map(|e| match e {
                ScanEvent::CandidateFound(candidate) => Some(candidate.clone()),
                _ => None,
            })
            .expect("disguised sqlite file must still be classified");
        assert!(
            matches!(candidate.origin, CandidateOrigin::Heuristic { ref detector_id, .. } if detector_id == "sqlite")
        );
        assert_eq!(candidate.risk, RiskLevel::HighRisk);
    }

    #[tokio::test]
    async fn heuristic_detector_flags_an_old_log_file_as_safe() {
        let fs = InMemoryFileSystem::new();
        fs.insert_file_with_age("root/server.log", 1024, Duration::from_secs(45 * 86_400));

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let candidate = events
            .iter()
            .find_map(|e| match e {
                ScanEvent::CandidateFound(candidate) => Some(candidate.clone()),
                _ => None,
            })
            .expect("old log must be classified");
        assert!(
            matches!(candidate.origin, CandidateOrigin::Heuristic { ref detector_id, .. } if detector_id == "old_log")
        );
        assert_eq!(candidate.risk, RiskLevel::Safe);
    }

    #[tokio::test]
    async fn a_file_already_pruned_under_a_rule_target_is_never_heuristically_scanned() {
        // Un blob binaire sous node_modules (déjà reconnu par la règle) ne doit jamais générer un
        // second candidat "large_binary" concurrent (docs/02-architecture.md §4.3).
        let fs = InMemoryFileSystem::new();
        fs.insert_file("root/package.json", 2);
        let big = HeuristicThresholds::default().large_binary_min_size.0 + 1;
        fs.insert_file("root/node_modules/pkg/blob.bin", big);

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &nodejs_rule_set(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let heuristic_candidates = events
            .iter()
            .filter(|e| matches!(e, ScanEvent::CandidateFound(candidate) if matches!(candidate.origin, CandidateOrigin::Heuristic { .. })))
            .count();
        assert_eq!(
            heuristic_candidates, 0,
            "files under a pruned ecosystem target must not be heuristically scanned"
        );
    }

    /// Seuil bas volontaire : les fichiers de test sont minuscules, un seuil réaliste (50 Mio par défaut)
    /// ne les rendrait jamais éligibles (docs/adr/0010, jalon Phase 11).
    fn duplicate_detection_rule_set() -> RuleSet {
        RuleSet {
            heuristics: HeuristicThresholds {
                duplicate_detection: wg_domain::rules::DuplicateDetectionConfig {
                    enabled: true,
                    min_size_bytes: FileSize::bytes(1),
                },
                ..HeuristicThresholds::default()
            },
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn identical_content_under_different_names_is_flagged_as_a_manual_duplicate() {
        let fs = InMemoryFileSystem::new();
        let content = b"identical payload, different file names".to_vec();
        fs.insert_file_with_content("root/report_final.csv", content.clone());
        fs.insert_file_with_content("root/report_final_copy.csv", content);
        fs.insert_file_with_content("root/unrelated.csv", b"different content entirely".to_vec());

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &duplicate_detection_rule_set(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let duplicate_candidates: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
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
            PathBuf::from("root/report_final_copy.csv"),
            "the alphabetically later path is the one flagged, the earlier one is kept"
        );
        assert!(matches!(
            &duplicate.origin,
            CandidateOrigin::DuplicateContent { duplicate_of, .. }
                if duplicate_of == Path::new("root/report_final.csv")
        ));
    }

    #[tokio::test]
    async fn duplicate_detection_is_inert_when_disabled() {
        let fs = InMemoryFileSystem::new();
        let content = b"identical payload".to_vec();
        fs.insert_file_with_content("root/a.bin", content.clone());
        fs.insert_file_with_content("root/b.bin", content);

        let sink = Arc::new(CountingSink(AtomicUsize::new(0), Mutex::new(Vec::new())));
        fs.scan(
            &[PathBuf::from("root")],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .unwrap();

        let events = sink.1.lock().unwrap();
        let any_duplicate = events.iter().any(|e| {
            matches!(
                e,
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
