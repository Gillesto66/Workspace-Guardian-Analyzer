# 02 — Architecture globale

## 1. Style architectural

Workspace Guardian applique une **Clean Architecture** (ports & adapters / hexagonale) avec les principes
**SOLID**, organisée en crates Cargo indépendantes pour forcer la séparation à la compilation (une
dépendance interdite est une erreur de build, pas une convention de code review).

Règle de dépendance (la seule qui compte, au sens d'Uncle Bob) : **les dépendances de code pointent
toujours vers l'intérieur**. Le domaine ne connaît ni Tokio, ni Rayon, ni `ignore`, ni Tauri, ni React.
L'infrastructure connaît le domaine (pour implémenter ses ports), jamais l'inverse.

```mermaid
flowchart TB
    subgraph Presentation["Presentation (Frameworks & Drivers)"]
        UI["React + TypeScript + Tailwind + shadcn/ui"]
        TauriCmds["Tauri v2 Commands / Events (src-tauri)"]
        CLI["wg-cli (binaire headless)"]
    end

    subgraph Application["Application (Use Cases)"]
        UC["wg-application\nScanWorkspaceUseCase, ClassifyResultsUseCase,\nExecuteCleanupUseCase, GenerateReportUseCase, ..."]
    end

    subgraph Domain["Domain (Entities + Ports)"]
        Entities["Entités & Value Objects\nCleanupCandidate, ScanSession, RuleSet, RiskLevel..."]
        Ports["Ports (traits)\nFileSystemPort, RulesRepositoryPort, TrashPort,\nHistoryRepositoryPort, ConfigRepositoryPort, ReportPort,\nPluginDetectorPort (docs/adr/0009)"]
    end

    subgraph Infra["Infrastructure (Adapters)"]
        InfraFs["wg-infra-fs\n(Real + InMemory + DryRun adapters\nignore::WalkParallel + Rayon + tokio::fs)"]
        InfraRules["wg-infra-rules\n(YAML loader, merge bundled+user)"]
        InfraTrash["wg-infra-trash\n(crate trash, spécifique par OS)"]
        InfraConfig["wg-infra-config\n(serde + directories)"]
        InfraHistory["wg-infra-history\n(JSONL append-only)"]
        InfraReport["wg-infra-report\n(JSON/CSV/HTML renderers)"]
        InfraWasm["wg-plugin-wasm\n(wasmtime sandbox, docs/adr/0009)"]
        InfraTestkit["wg-testkit\n(InMemoryFileSystem, fixtures synthétiques)"]
    end

    UI <--> TauriCmds
    CLI --> UC
    TauriCmds --> UC
    UC --> Entities
    UC --> Ports
    InfraFs -.implémente.-> Ports
    InfraRules -.implémente.-> Ports
    InfraTrash -.implémente.-> Ports
    InfraConfig -.implémente.-> Ports
    InfraHistory -.implémente.-> Ports
    InfraReport -.implémente.-> Ports
    InfraWasm -.implémente.-> Ports
    InfraTestkit -.implémente.-> Ports
```

**Écart pragmatique assumé vs Clean Architecture "manuel" :** les ports (traits) sont colocalisés dans
`wg-domain` plutôt que dans une crate séparée. Dans un espace de travail Cargo, ce choix évite un cycle de
crates artificiel (les ports référencent des types du domaine) sans violer la règle de dépendance : les
adaptateurs d'infrastructure dépendent de `wg-domain`, jamais l'inverse.

## 2. Composition root et injection de dépendances

Il n'y a pas de conteneur DI magique (pas idiomatique en Rust). La **composition root** est un point
unique et explicite, situé dans `apps/desktop/src-tauri/src/composition.rs` (et son équivalent
`crates/wg-cli/src/composition.rs` pour le binaire CLI) : une fonction qui construit chaque adaptateur
concret et les assemble derrière des `Arc<dyn Trait>` injectés dans les Use Cases de `wg-application`.

```rust
// apps/desktop/src-tauri/src/composition.rs (extrait illustratif)
pub struct AppContainer {
    pub scan_workspace: Arc<ScanWorkspaceUseCase>,
    pub execute_cleanup: Arc<ExecuteCleanupUseCase>,
    pub generate_report: Arc<GenerateReportUseCase>,
    // ...
}

pub fn build_container(config: &AppConfig) -> anyhow::Result<AppContainer> {
    let fs: Arc<dyn FileSystemPort> = Arc::new(WalkParallelFileSystem::new(config.io.clone()));
    let rules: Arc<dyn RulesRepositoryPort> = Arc::new(TomlRulesRepository::new(config.rules_dirs())?);
    let trash: Arc<dyn TrashPort> = Arc::new(SystemTrash::default());
    let history: Arc<dyn HistoryRepositoryPort> = Arc::new(JsonlHistoryRepository::new(config.data_dir())?);

    let scan_workspace = Arc::new(ScanWorkspaceUseCase::new(fs.clone(), rules.clone()));
    let execute_cleanup = Arc::new(ExecuteCleanupUseCase::new(fs.clone(), trash.clone(), history.clone()));
    let generate_report = Arc::new(GenerateReportUseCase::new(history.clone()));

    Ok(AppContainer { scan_workspace, execute_cleanup, generate_report })
}
```

Ce même conteneur est réutilisé tel quel par `wg-cli`, ce qui garantit que **le moteur est testable et
utilisable sans jamais démarrer Tauri** — un critère fort pour les tests d'intégration et pour un futur
usage CI/scripting.

## 3. Application des principes SOLID

| Principe | Application concrète |
|---|---|
| **S**ingle Responsibility | Une crate = une responsabilité (parcours FS, règles, trash, config, historique, rapport). Un Use Case = une action métier. |
| **O**pen/Closed | Le moteur de règles contextuelles est piloté par des fichiers YAML externes (`rules/ecosystems/*.yaml`) : ajouter un écosystème n'implique aucune recompilation ni modification du code du cœur. |
| **L**iskov Substitution | Tout adaptateur (`WalkParallelFileSystem`, `InMemoryFileSystem` de test) est interchangeable derrière `FileSystemPort` sans changer le comportement observable attendu par les Use Cases. |
| **I**nterface Segregation | Les ports sont volontairement petits et spécifiques (`FileSystemPort`, `TrashPort`, `RulesRepositoryPort`, ...) plutôt qu'un unique "GodPort". |
| **D**ependency Inversion | Le domaine définit les traits ; l'infrastructure les implémente. `wg-application` ne dépend d'aucun crate d'I/O concret (`tokio`, `ignore`, `trash`, `rusqlite`...), seulement de `wg-domain`. |

## 4. Le moteur de scan — architecture interne

### 4.1 Vue d'ensemble : flux en streaming, jamais d'arbre complet en mémoire

Contrainte forte du besoin : *"Aucun chargement complet en mémoire"*. L'architecture retenue est un
**pipeline d'événements** (`ScanEvent`) produit par le moteur de scan et consommé au fil de l'eau par la
couche application, qui ne matérialise que des **agrégats bornés** (candidats de nettoyage, statistiques,
top-N des plus gros éléments) — jamais l'arbre complet des fichiers visités.

```mermaid
flowchart LR
    Walker["ignore::WalkParallel\n(un walker par racine de scan)"] -->|DirEntry| Dispatch["Répartiteur Rayon\n(work-stealing)"]
    Dispatch --> TriggerCheck["Détection Trigger Files\n(wg-domain::rules_engine)"]
    Dispatch --> Heuristics["Détecteurs heuristiques\n(archives, vidéos, logs, sqlite, iso...)"]
    TriggerCheck -->|Ecosystem détecté| Prune["Pruning\n(cible reconnue -> calcul de taille agrégée\nsans analyse fine plus profonde)"]
    Prune --> SizeCompute["Calcul de taille rapide\n(parallélisé, syscalls minimaux)"]
    Heuristics --> Emit
    SizeCompute --> Emit["Emission ScanEvent\n(mpsc channel borné)"]
    Emit --> Aggregator["Agrégateur (wg-application)\nconstruit CleanupCandidate[]\n+ ScanStats\n+ Top-N tree (lazy)"]
    Aggregator --> UIBridge["Pont Tauri (events)\n / sortie CLI"]
```

### 4.2 Parcours optimisé et pruning

- Le walker s'appuie sur la crate `ignore` (`WalkParallel`), qui encapsule déjà un parcours parallèle
  éprouvé (utilisé par ripgrep) au-dessus de `walkdir`. On désactive son support `.gitignore` implicite par
  défaut (le besoin ici n'est pas de respecter les ignores Git mais de **tout voir** pour décider), sauf
  option utilisateur explicite "respecter les .gitignore du projet".
- **Pruning** : dès qu'un répertoire est reconnu comme cible d'une règle d'écosystème (ex. `node_modules`),
  le moteur arrête la **descente sémantique** (détection de trigger files, heuristiques fichier par
  fichier) dans ce sous-arbre — il ne reste plus qu'à en calculer la taille agrégée le plus vite possible.
  C'est la seule descente encore nécessaire (aucun OS ne fournit la taille récursive d'un dossier sans
  parcours, sauf systèmes de fichiers à quotas spécifiques hors périmètre).
- Le calcul de taille post-pruning utilise un parcours "léger" dédié : lecture d'entrées de répertoire par
  lots (`readdir`), un seul appel `metadata`/`lstat` par entrée pour récupérer la taille, sans allocation
  de chemin complet inutile, distribué sur le pool Rayon par sous-dossier (chaque sous-dossier de premier
  niveau d'un `node_modules` est une unité de travail indépendante — bon grain pour le work-stealing).

### 4.3 Détection heuristique (indépendante des écosystèmes)

Exécutée sur les fichiers **non prunés** (donc hors dossiers déjà reconnus comme cibles) afin d'éviter le
travail redondant. Combine :
- Extension de fichier (rapide, premier filtre).
- Sniffing de magic bytes pour lever les ambiguïtés ou confirmer un type sans dépendre d'une extension
  trompeuse (ex. reconnaître un fichier SQLite via son en-tête `SQLite format 3\0`, un ISO via sa signature
  `CD001`, indépendamment de l'extension déclarée). Lecture paresseuse (docs/adr/0018) : la signature n'est
  lue que pour un fichier déjà candidat par extension ou taille, jamais pour tous les fichiers.
- Seuils configurables (taille minimale pour "gros binaire", âge minimal pour "log ancien", etc.) — voir
  doc 05.

### 4.4 Annulation

Un `tokio_util::sync::CancellationToken` est créé par session de scan et cloné dans chaque tâche Rayon /
Tokio. Chaque unité de travail (traitement d'une nouvelle entrée de répertoire, ou d'un lot d'entrées)
vérifie le token avant de continuer. Le budget de granularité est calibré pour qu'aucune unité de travail
ne dépasse quelques dizaines de millisecondes, garantissant un arrêt perçu quasi instantané.

### 4.5 Reprise (checkpointing)

À intervalle régulier, l'agrégateur persiste un `ScanCheckpoint` (liste des sous-répertoires racines de
premier niveau déjà entièrement traités + statistiques partielles) dans le répertoire de données de
l'application. Si une session de scan est interrompue (annulation volontaire ou crash), une reprise
ultérieure sur la même racine peut sauter les sous-arbres marqués complets sans les retraiter — garantissant
l'idempotence (pas de double comptage) par construction, puisque chaque sous-arbre de premier niveau n'est
jamais traité deux fois pour une même session.

### 4.6 Abstraction du système de fichiers — le cœur ne touche jamais le disque

**Règle architecturale non négociable** : ni `wg-domain` ni `wg-application` n'importent `std::fs`,
`tokio::fs`, ou tout appel syscall direct. Tout accès au système de fichiers — lecture d'un répertoire,
métadonnées, échantillon d'octets pour le sniffing heuristique (doc 05 §7), déplacement vers la corbeille,
suppression définitive — transite exclusivement par les ports du domaine (`FileSystemPort`, `TrashPort`,
doc 04 §7). Ce n'est pas qu'une convention : c'est vérifié mécaniquement (voir "fitness function" ci-dessous).

Trois adaptateurs concrets implémentent ces ports, tous interchangeables derrière les mêmes traits
(Liskov Substitution) :

```mermaid
flowchart LR
    Port["FileSystemPort / TrashPort\n(traits définis dans wg-domain)"]
    Real["RealFileSystem\n(wg-infra-fs)\nignore::WalkParallel + Rayon + tokio::fs\nutilisé en production"]
    InMemory["InMemoryFileSystem\n(wg-testkit)\narbre simulé en mémoire, latence injectable\nutilisé en tests unitaires/intégration/perf"]
    DryRun["DryRunFileSystemDecorator\n(wg-infra-fs)\nenveloppe RealFileSystem :\nlectures passthrough, écritures/suppressions\njournalisées mais jamais exécutées"]

    Port -.implémenté par.-> Real
    Port -.implémenté par.-> InMemory
    Port -.implémenté par.-> DryRun
    DryRun -->|délègue les lectures| Real
```

- **`RealFileSystem`** (`wg-infra-fs`) : l'adaptateur de production, détaillé en §4.2–4.4.
- **`InMemoryFileSystem`** (nouvelle crate `wg-testkit`, partagée par les tests unitaires de
  `wg-application`, les tests d'intégration de `wg-infra-fs`, et les scénarios de performance — doc 07
  §4) : simule un arbre de fichiers arbitrairement grand sans toucher au disque, avec une latence
  artificielle configurable par appel pour valider la concurrence et les bornes mémoire du moteur.
- **`DryRunFileSystemDecorator`** (`wg-infra-fs`) : implémente le **pattern Décorateur** plutôt qu'une
  branche conditionnelle `if dry_run` dispersée dans les Use Cases. Il enveloppe `RealFileSystem` : les
  opérations de lecture (scan, metadata) passent intégralement (le rapport dry-run doit refléter l'état
  réel du disque), mais toute opération d'écriture (`TrashPort::move_to_trash`,
  `TrashPort::delete_permanently`) est interceptée, journalisée comme "aurait supprimé X" et retourne un
  succès simulé sans jamais appeler le système réel. Le mode dry-run devient ainsi un choix de **câblage
  dans la composition root** (quel adaptateur injecter) plutôt qu'une logique métier — application directe
  d'Ouvert/Fermé : `ExecuteCleanupUseCase` ne sait même pas qu'il tourne en dry-run.

**Bénéfices concrets, dans l'ordre du besoin exprimé :**
1. *Tests unitaires* : `wg-application` est testé exhaustivement contre `InMemoryFileSystem`, sans
   `tempfile`, sans E/S disque, donc rapide et déterministe (pas de flakiness liée au système de fichiers
   de la machine CI).
2. *Simulations (dry-run)* : garantie structurelle — pas seulement testée — qu'aucune écriture disque n'a
   lieu en dry-run, puisque l'adaptateur injecté ne sait physiquement pas écrire.
3. *Évolution future* : un nouvel adaptateur (ex. accès à un stockage distant, ou un futur mode "audit
   seul" en entreprise) s'ajoute sans toucher au domaine ni à l'application.

**Fitness function (vérification automatisée, pas seulement une convention de revue de code)** : un job CI
dédié (`xtask check-fs-boundary`, exécuté dans `ci.yml`) grep l'arborescence de `crates/wg-domain` et
`crates/wg-application` à la recherche d'imports interdits (`std::fs`, `tokio::fs`, `std::os::*::fs`) et
échoue la build si l'un d'eux apparaît hors des crates `wg-infra-*`/`wg-testkit` explicitement autorisées.
Cela transforme la règle architecturale en garde-fou vérifié à chaque commit, plutôt qu'en discipline
reposant sur la seule vigilance des relecteurs.

## 5. Le moteur de règles contextuelles (aperçu — détail en doc 05)

Le moteur de règles est un **service du domaine**, alimenté par un `RulesRepositoryPort` implémenté en
infrastructure (`wg-infra-rules`) qui charge des fichiers **YAML** déclaratifs (règles embarquées par
défaut + surcouche utilisateur, via `serde_yaml`). Le cœur applicatif ne connaît que la structure `RuleSet`
(types du domaine), jamais le format de fichier sous-jacent — on pourrait demain remplacer YAML par un
autre format sans toucher au domaine ni à l'application (voir doc 05 §2 pour la justification du choix
YAML et le risque de maintenance associé à `serde_yaml`, assumé et mitigé).

## 6. Communication Backend ↔ Frontend (Tauri v2)

```mermaid
sequenceDiagram
    participant UI as React UI
    participant Cmd as Tauri Commands
    participant UC as Use Cases (wg-application)
    participant Engine as Moteur de scan

    UI->>Cmd: invoke("start_scan", { roots, options })
    Cmd->>UC: ScanWorkspaceUseCase::execute(...)
    UC->>Engine: lance le pipeline (spawn tâche Tokio)
    loop toutes les ~150ms ou par lot d'événements
        Engine-->>UC: ScanEvent (progress, candidate found, warning)
        UC-->>Cmd: événement traduit en DTO
        Cmd-->>UI: emit("scan://progress", dto)
    end
    UI->>Cmd: invoke("cancel_scan", { session_id })
    Cmd->>Engine: cancellation_token.cancel()
    Engine-->>UI: emit("scan://cancelled")
```

- Les commandes Tauri (`#[tauri::command]`) sont des **adaptateurs fins** : elles désérialisent l'entrée,
  appellent un Use Case, sérialisent la sortie/erreur. Aucune logique métier n'y réside.
- Les mises à jour de progression utilisent le système d'événements Tauri (`app.emit`) plutôt que du
  polling, avec un **débit contrôlé** (coalescing des `ScanEvent` sur une fenêtre de ~100-150 ms) pour ne
  jamais inonder le pont IPC lors du scan de millions de fichiers.
- Toute la sérialisation des DTO transite par `serde`.

## 7. Frontend — organisation par feature (pas par type de fichier)

```
apps/desktop/src/
  app/                 # bootstrap, providers (React Query, thème, router)
  features/
    scan/              # écran de lancement + progression de scan
    results/           # arbre de résultats virtualisé, filtres, tri, recherche
    cleanup/           # écran de validation / confirmation / suppression
    history/           # historique des nettoyages, comparaison avant/après
    reports/           # export JSON/CSV/HTML, statistiques
    settings/          # seuils, exclusions permanentes, gestion des règles
  components/ui/       # primitives shadcn/ui
  lib/                 # client Tauri typé, utilitaires formatage (tailles, dates)
  stores/              # état client (Zustand) : sélection, filtres, favoris
```

Chaque `feature/*` est une verticale autonome (composants + hooks + état local), en cohérence avec la
séparation stricte des responsabilités appliquée côté backend.

## 8. Observabilité et journalisation

- `tracing` structure chaque session de scan comme un **span** racine (`scan_session_id` en attribut de
  corrélation), avec des spans enfants par sous-opération (parcours, règles, heuristiques, agrégation).
- `tracing-appender` écrit un fichier de log journalier avec rotation, dans le répertoire de données de
  l'application (`directories::ProjectDirs`), consultable depuis l'UI ("Afficher les journaux").
- Toute action de suppression (même en dry-run) génère une entrée de log **immuable** distincte du fichier
  d'historique fonctionnel (doc 04), pour l'audit.

## 9. Sécurité de la suppression — flux détaillé

```mermaid
flowchart TD
    A[Sélection des candidats] --> B{Mode dry-run ?}
    B -- Oui --> C[Simulation complète, aucun accès disque en écriture, rapport généré]
    B -- Non --> D[Écran de validation explicite\nliste + tailles + niveaux de risque]
    D --> E{Candidats ReviewRecommended/Advanced/HighRisk présents ?}
    E -- Oui --> F[Revue individuelle obligatoire]
    E -- Non --> G[Confirmation globale]
    F --> G
    G --> H[Re-vérification état\n(taille/mtime/existence) juste avant action]
    H --> I{Changement détecté depuis le scan ?}
    I -- Oui --> J[Retrait du lot + notification]
    I -- Non --> K{Corbeille système disponible ?}
    K -- Oui --> L[Déplacement vers la corbeille]
    K -- Non --> M[Confirmation textuelle supplémentaire\n\"suppression définitive\"]
    M --> N[Suppression directe]
    L --> O[Entrée d'historique + log]
    N --> O
    J --> O
```

## 10. Résumé des crates (voir doc 03 pour l'arborescence complète des fichiers)

| Crate | Rôle | Dépend de |
|---|---|---|
| `wg-domain` | Entités, Value Objects, ports (traits), services de domaine purs (matching de règles, classification) | rien (std + serde + thiserror uniquement) |
| `wg-application` | Use Cases, orchestration, DTOs applicatifs | `wg-domain` |
| `wg-infra-fs` | Adaptateurs `FileSystemPort`/`TrashPort` : `RealFileSystem` (ignore/walkdir + rayon + tokio) et `DryRunFileSystemDecorator` | `wg-domain` |
| `wg-infra-rules` | Adaptateur `RulesRepositoryPort` (chargement/fusion YAML via `serde_yaml`) | `wg-domain` |
| `wg-testkit` | Adaptateur de test `InMemoryFileSystem` + fixtures synthétiques partagées (tests unitaires, intégration, performance) | `wg-domain` |
| `wg-infra-trash` | Adaptateur `TrashPort` (crate `trash`) | `wg-domain` |
| `wg-infra-config` | Adaptateur `ConfigRepositoryPort` (serde + directories) | `wg-domain` |
| `wg-infra-history` | Adaptateur `HistoryRepositoryPort` (JSONL) | `wg-domain` |
| `wg-infra-report` | Adaptateur `ReportGeneratorPort` (JSON/CSV/HTML) | `wg-domain` |
| `wg-plugin-wasm` | Adaptateur `PluginDetectorPort` : Tier 2 du moteur de règles, plugins WASM sandboxés (docs/adr/0009) | `wg-domain`, `wasmtime` |
| `wg-cli` | Binaire headless, composition root alternative | `wg-application`, tous les `wg-infra-*` |
| `apps/desktop/src-tauri` | Commandes Tauri, composition root desktop | `wg-application`, tous les `wg-infra-*` |
| `apps/desktop` (frontend) | React/TS/Tailwind/shadcn UI | `@tauri-apps/api` |
| `xtask` | Outillage dev (fixtures, benchmarks, validation de schéma de règles) | interne uniquement |
