# 04 — Modèle de données et structures Rust principales

Toutes les structures ci-dessous vivent dans `wg-domain` sauf mention contraire. Le code est illustratif
(pédagogique pour la revue d'architecture), pas un livrable final ligne à ligne — il sera affiné en Phase 0.

## 1. Principe directeur : pas d'arbre complet en mémoire

Le modèle **n'a volontairement pas** de type `struct Tree { children: Vec<Tree> }` représentant l'intégralité
du système de fichiers scanné. À la place :

- Le moteur produit un **flux d'événements** (`ScanEvent`) consommé au fil de l'eau.
- Seuls des **agrégats bornés** sont conservés en mémoire : la liste des `CleanupCandidate` (dont le
  nombre est de l'ordre de quelques dizaines de milliers dans les pires cas réalistes — un candidat par
  dossier reconnu, pas par fichier), des statistiques scalaires, et un "Top-N" configurable des plus gros
  éléments.
- L'arbre affiché dans l'UI (pour l'exploration manuelle, hors candidats déjà classifiés) est reconstruit
  **à la demande** : ouvrir un nœud dans l'UI déclenche un appel `read_dir` ciblé, jamais une relecture
  d'un arbre pré-calculé intégralement.

## 2. Value Objects

```rust
/// Taille en octets. Newtype pour éviter la confusion avec d'autres u64 (durées, compteurs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FileSize(pub u64);

impl FileSize {
    pub const ZERO: FileSize = FileSize(0);

    pub fn saturating_add(self, other: FileSize) -> FileSize {
        FileSize(self.0.saturating_add(other.0))
    }

    /// Formatage humain (Ko/Mo/Go/To) — logique pure, testable unitairement.
    pub fn human_readable(&self) -> String { /* ... */ }
}

/// Score de confiance de détection, borné [0.0, 1.0].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Confidence(f32);

impl Confidence {
    pub fn new(value: f32) -> Self {
        Self(value.clamp(0.0, 1.0))
    }
}

/// Niveau de risque associé à un candidat de nettoyage (4 niveaux depuis la V3, voir
/// docs/adr/0014-risk-level-four-tiers.md ; anciennement 3 niveaux Safe/Caution/Manual en V1/V2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RiskLevel {
    /// Régénérable de façon quasi certaine (ex. node_modules, target, .venv).
    Safe,
    /// Généralement régénérable mais nécessite une vérification humaine (ex. dist/, build/ pouvant
    /// contenir des artefacts commités intentionnellement dans certains projets). Anciennement `Caution`.
    ReviewRecommended,
    /// Correspond à une règle personnalisée (plugin Tier 2 ou Custom Cleanup) ou nécessite une
    /// compréhension technique du candidat — jamais assigné par une règle d'écosystème Tier 1 bundlée.
    Advanced,
    /// Ne doit jamais être proposé en sélection groupée automatique (ex. dumps de base de données,
    /// fichiers détectés par heuristique seule sans règle contextuelle validée). Anciennement `Manual`.
    HighRisk,
}

/// Identifiant unique et stable d'un candidat (persisté dans l'historique).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CandidateId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ScanSessionId(pub Uuid);
```

## 3. Origine d'un candidat (règle contextuelle vs heuristique)

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CandidateOrigin {
    /// Détecté via une règle d'écosystème déclenchée par un trigger file.
    EcosystemRule {
        ecosystem_id: String,       // ex. "nodejs"
        trigger_file: PathBuf,      // ex. "/workspace/app/package.json"
        rule_target_id: String,     // ex. "node_modules"
    },
    /// Détecté par un détecteur heuristique indépendant des écosystèmes.
    Heuristic {
        detector_id: String,        // ex. "large_binary", "sqlite_db", "iso_image"
        matched_signal: String,     // ex. "magic-bytes:SQLite format 3", "extension:.iso"
    },
    /// Nom de dossier reconnu (ex. "node_modules") mais sans trigger file corrélé à sa racine parente
    /// attendue — confiance dégradée, jamais promu en Safe.
    OrphanHeuristic {
        expected_ecosystem_id: String,
    },
}
```

## 4. Entité centrale : `CleanupCandidate`

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupCandidate {
    pub id: CandidateId,
    pub path: PathBuf,
    pub kind: CandidateKind,          // Directory | File
    pub size: FileSize,
    pub origin: CandidateOrigin,
    pub risk: RiskLevel,
    pub confidence: Confidence,
    pub category: CleanupCategory,    // BuildCache, Dependencies, VirtualEnv, Logs, Archive, ...
    pub last_modified: SystemTime,
    pub description: String,          // texte affiché à l'utilisateur, dérivé de la règle/détecteur
    pub is_excluded_permanently: bool,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CandidateKind { Directory, File }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CleanupCategory {
    Dependencies, BuildCache, VirtualEnv, Logs, Archive, VideoMedia,
    DatabaseFile, SqlDump, IsoImage, LargeBinary, Other,
}
```

## 5. Session de scan et statistiques

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSession {
    pub id: ScanSessionId,
    pub roots: Vec<PathBuf>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub status: ScanStatus,
    pub stats: ScanStats,
    pub checkpoints: Vec<ScanCheckpoint>,
    pub options: ScanOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScanStatus { Running, Paused, Cancelled, Completed, Failed }

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanStats {
    pub files_scanned: u64,
    pub directories_scanned: u64,
    pub bytes_scanned: u64,
    pub candidates_found: u64,
    pub reclaimable_bytes: u64,
    pub errors: u64,
    pub permission_denied: u64,
    pub symlinks_skipped: u64,
    pub network_paths_detected: u64,
    pub duration: Duration,
}

/// Un checkpoint marque un sous-arbre racine (premier niveau sous une racine de scan) comme
/// entièrement traité, permettant une reprise idempotente (voir doc 01 §7).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanCheckpoint {
    pub root: PathBuf,
    pub completed_subpaths: Vec<PathBuf>,
    pub saved_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptions {
    pub follow_symlinks: bool,               // défaut: false
    pub respect_gitignore: bool,             // défaut: false
    pub include_network_paths: bool,         // défaut: false (avertissement si détecté)
    pub max_parallelism: Option<usize>,      // défaut: None -> auto (num_cpus, réduit si FS rotatif/réseau)
    pub heuristic_thresholds: HeuristicThresholds,
    pub permanent_exclusions: Vec<PathBuf>,
    pub dry_run: bool,
}
```

## 6. Flux d'événements (le "contrat" du moteur de scan)

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScanEvent {
    Started { session_id: ScanSessionId, roots: Vec<PathBuf> },
    DirectoryEntered { path: PathBuf },
    EcosystemDetected { root: PathBuf, ecosystem_id: String, trigger_file: PathBuf },
    CandidateFound(CleanupCandidate),
    Progress(ScanStats),
    Warning(ScanWarning),
    Checkpoint(ScanCheckpoint),
    Completed(ScanStats),
    Cancelled { at: DateTime<Utc>, partial_stats: ScanStats },
    Failed { error: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScanWarning {
    PermissionDenied { path: PathBuf },
    SymlinkCycleDetected { path: PathBuf },
    NetworkFilesystemDetected { path: PathBuf },
    IoError { path: PathBuf, message: String },
    LockedFile { path: PathBuf },
}
```

`wg-infra-fs` produit ces événements sur un `tokio::sync::mpsc::Sender<ScanEvent>` **borné** (backpressure
intentionnelle : si le consommateur — pont Tauri ou CLI — prend du retard, le moteur ralentit plutôt que
d'accumuler indéfiniment en mémoire).

## 7. Ports (traits) — contrats du domaine

Ces deux traits (`FileSystemPort`, `TrashPort`) forment, à eux deux, **l'intégralité** de la surface par
laquelle Workspace Guardian touche un système de fichiers. Aucun autre point d'entrée n'existe : ni
`wg-domain` ni `wg-application` n'ont de moyen d'appeler `std::fs`/`tokio::fs` directement (règle
architecturale vérifiée mécaniquement, voir doc 02 §4.6). C'est ce qui rend possible les trois adaptateurs
interchangeables (`RealFileSystem`, `InMemoryFileSystem`, `DryRunFileSystemDecorator`) sans aucun
changement de ces signatures.

```rust
#[async_trait]
pub trait FileSystemPort: Send + Sync {
    /// Lance un scan complet, produit un flux de ScanEvent jusqu'à Completed/Cancelled/Failed.
    async fn scan(
        &self,
        options: &ScanOptions,
        cancellation: CancellationToken,
        events_tx: mpsc::Sender<ScanEvent>,
    ) -> anyhow::Result<()>;

    /// Lecture ciblée pour l'expansion à la demande de l'arbre côté UI (pas de scan complet).
    async fn read_dir_shallow(&self, path: &Path) -> anyhow::Result<Vec<EntryInfo>>;

    async fn metadata(&self, path: &Path) -> anyhow::Result<EntryMetadata>;

    /// Échantillon d'octets en tête de fichier, utilisé par les détecteurs heuristiques (doc 05 §7)
    /// pour le sniffing de magic bytes — le domaine ne lit jamais un fichier lui-même.
    async fn read_sample(&self, path: &Path, max_bytes: usize) -> anyhow::Result<Vec<u8>>;
}

pub trait RulesRepositoryPort: Send + Sync {
    fn load_rule_set(&self) -> anyhow::Result<RuleSet>;
    fn reload(&self) -> anyhow::Result<RuleSet>; // hot-reload après édition utilisateur
}

#[async_trait]
pub trait TrashPort: Send + Sync {
    fn is_available_for(&self, path: &Path) -> bool;
    async fn move_to_trash(&self, paths: &[PathBuf]) -> anyhow::Result<TrashReceipt>;
    async fn delete_permanently(&self, paths: &[PathBuf]) -> anyhow::Result<()>;
}
```

### Adaptateurs concrets (implémentations interchangeables)

| Adaptateur | Crate | Comportement sur les écritures (`TrashPort`) | Comportement sur les lectures (`FileSystemPort`) |
|---|---|---|---|
| `RealFileSystem` | `wg-infra-fs` | Exécute réellement (corbeille système ou suppression définitive) | Accès disque réel |
| `InMemoryFileSystem` | `wg-testkit` | Simule en mémoire, aucun effet de bord réel | Lit un arbre synthétique en mémoire (latence injectable) |
| `DryRunFileSystemDecorator` | `wg-infra-fs` | Journalise l'intention ("aurait supprimé X, Y octets") et retourne un succès simulé, **n'appelle jamais** l'adaptateur réel sous-jacent | Délègue intégralement à `RealFileSystem` (le rapport dry-run doit refléter l'état réel du disque) |

Le choix de l'adaptateur est fait une seule fois, dans la composition root (doc 02 §2), en fonction de
`ScanOptions::dry_run` — jamais par une condition dispersée dans un Use Case.

pub trait ConfigRepositoryPort: Send + Sync {
    fn load(&self) -> anyhow::Result<AppConfig>;
    fn save(&self, config: &AppConfig) -> anyhow::Result<()>;
}

pub trait HistoryRepositoryPort: Send + Sync {
    fn record(&self, entry: &CleanupHistoryEntry) -> anyhow::Result<()>;
    fn list(&self, filter: &HistoryFilter) -> anyhow::Result<Vec<CleanupHistoryEntry>>;
}

pub trait ReportGeneratorPort: Send + Sync {
    fn generate_json(&self, session: &ScanSession, candidates: &[CleanupCandidate]) -> anyhow::Result<String>;
    fn generate_csv(&self, candidates: &[CleanupCandidate]) -> anyhow::Result<String>;
    fn generate_html(&self, session: &ScanSession, candidates: &[CleanupCandidate]) -> anyhow::Result<String>;
}
```

## 8. Historique et comparaison avant/après

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupHistoryEntry {
    pub id: Uuid,
    pub session_id: ScanSessionId,
    pub executed_at: DateTime<Utc>,
    pub dry_run: bool,
    pub items: Vec<CleanupHistoryItem>,
    pub total_reclaimed: FileSize,
    pub disk_usage_before: FileSize,
    pub disk_usage_after: Option<FileSize>, // rempli après ré-mesure post-suppression
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupHistoryItem {
    pub path: PathBuf,
    pub size: FileSize,
    pub origin: CandidateOrigin,
    pub outcome: CleanupOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CleanupOutcome {
    MovedToTrash,
    DeletedPermanently,
    Failed { reason: String },
    SkippedStateChanged, // le candidat avait changé depuis le scan (voir doc 01 §8)
}
```

## 9. Modèle de règles (détaillé en doc 05, aperçu structurel ici)

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleSet {
    pub ecosystems: Vec<EcosystemRule>,
    pub heuristics: HeuristicThresholds,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcosystemRule {
    pub id: String,
    pub name: String,
    pub triggers: Vec<TriggerFile>,
    pub targets: Vec<CleanupTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerFile {
    pub file_name: String, // ex. "package.json", supporte aussi des patterns glob simples
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupTarget {
    pub id: String,
    pub pattern: String,        // relatif à la racine où le trigger a été trouvé, ex. "node_modules"
    pub kind: CandidateKind,
    pub risk: RiskLevel,
    pub category: CleanupCategory,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeuristicThresholds {
    pub large_binary_min_size: FileSize,       // défaut 200 Mo
    pub old_log_min_age_days: u32,             // défaut 30 jours
    pub archive_extensions: Vec<String>,
    pub video_extensions: Vec<String>,
    pub enable_magic_bytes_sniffing: bool,     // défaut true
}
```

## 10. Diagramme de classes simplifié

```mermaid
classDiagram
    class ScanSession {
        +ScanSessionId id
        +Vec~PathBuf~ roots
        +ScanStatus status
        +ScanStats stats
        +ScanOptions options
    }
    class CleanupCandidate {
        +CandidateId id
        +PathBuf path
        +FileSize size
        +RiskLevel risk
        +Confidence confidence
        +CandidateOrigin origin
    }
    class CandidateOrigin {
        <<enum>>
        EcosystemRule
        Heuristic
        OrphanHeuristic
    }
    class EcosystemRule {
        +String id
        +Vec~TriggerFile~ triggers
        +Vec~CleanupTarget~ targets
    }
    class CleanupHistoryEntry {
        +Uuid id
        +DateTime executed_at
        +Vec~CleanupHistoryItem~ items
        +FileSize total_reclaimed
    }

    ScanSession "1" --> "many" CleanupCandidate : produit
    CleanupCandidate --> CandidateOrigin
    CandidateOrigin --> EcosystemRule : référence par id
    CleanupHistoryEntry --> CleanupCandidate : capture un instantané
```

## 11. Note sur le typage des erreurs

- `wg-domain` utilise `thiserror` pour des erreurs **typées et exhaustives** (`DomainError`), car le
  domaine doit pouvoir raisonner précisément (ex. distinguer `PermissionDenied` de `PathNotFound` pour
  décider du comportement — voir doc 01).
- `wg-application` et les crates d'infrastructure utilisent `anyhow` aux frontières (imposé par le besoin)
  pour la propagation ergonomique vers les couches supérieures (Tauri commands, CLI), qui se contentent
  d'afficher un message à l'utilisateur. La conversion `DomainError -> anyhow::Error` est automatique via
  `#[from]`/`?`, sans perte d'information (le message conserve la variante d'origine).
