# 05 — Spécification du moteur de règles contextuelles

## 1. Objectif

Permettre de détecter, pour un dossier donné, à quel(s) écosystème(s) il appartient (via des **trigger
files**) et quelles cibles de nettoyage en découlent — **sans jamais modifier le code du cœur** pour
ajouter un nouvel écosystème. C'est l'application concrète du principe Ouvert/Fermé (SOLID) au domaine
métier de Workspace Guardian.

## 2. Deux niveaux d'extensibilité

| Niveau | Mécanisme | Statut | Usage |
|---|---|---|---|
| **Tier 1 — Règles déclaratives** | Fichiers **YAML** (`rules/ecosystems/*.yaml`), chargés par `wg-infra-rules`, décrivant triggers + cibles | v1 (obligatoire, couvre ~95% des cas) | Ajouter Node, Rust, Python, PHP, Dart, Go, Java, .NET, Ruby, C/C++... |
| **Tier 2 — Plugins WASM** | Trait `EcosystemDetector` compilé en WASM, exécuté sandboxé (`wasmtime`) via `wg-plugin-wasm` | v2+ (roadmap, non bloquant pour v1) | Logique de détection avancée impossible à exprimer en données pures (ex. analyse de contenu, détection de monorepo avec règles conditionnelles complexes) |

Le Tier 1 couvre l'intégralité du besoin exprimé (liste des écosystèmes citée dans la demande). Le Tier 2
est une porte de sortie architecturale documentée pour ne jamais bloquer un cas avancé futur, mais n'est
**pas nécessaire** pour livrer v1.

### Pourquoi YAML plutôt que TOML

Choix explicite (voir ADR `docs/adr/0003-yaml-rules-format.md`) : YAML permet des listes et des structures
imbriquées plus lisibles pour ce cas d'usage (plusieurs triggers, plusieurs cibles par écosystème) qu'un
TOML équivalent qui multiplie les tables `[[triggers]]`/`[[targets]]`. YAML est aussi le format déjà
familier de l'essentiel des développeurs ciblés (CI, Kubernetes, Docker Compose), ce qui abaisse la
barrière d'entrée pour un contributeur qui veut ajouter un écosystème — objectif direct du critère
d'acceptation "ajouter un écosystème sans toucher au cœur, en moins d'une heure" (doc 06/07).

**Risque technique assumé** : l'écosystème Rust de parsing YAML est moins stabilisé que celui de TOML
(`serde_yaml`, la crate de référence historique, est en mode maintenance depuis 2024). Décision : utiliser
`serde_yaml` épinglé à une version précise dans `Cargo.lock`, avec un test de compatibilité dans la CI ; en
cas de blocage futur (faille de sécurité non corrigée, incompatibilité serde), bascule documentée vers un
fork maintenu (`serde_yml`) ou vers `saphyr` — le point d'accès étant entièrement confiné à
`wg-infra-rules::yaml_loader`, ce changement resterait invisible du domaine et de l'application (bénéfice
direct de l'inversion de dépendance, doc 02). Voir doc 08 §1 pour le détail de cette décision.

## 3. Anatomie d'une règle d'écosystème (Tier 1)

```yaml
# rules/ecosystems/nodejs.yaml

ecosystem:
  id: nodejs
  name: "Node.js / JavaScript / TypeScript"
  version: 1

# Un écosystème peut avoir plusieurs triggers alternatifs (n'importe lequel suffit à l'activer).
triggers:
  - file: package.json
  - file: package-lock.json
  - file: pnpm-lock.yaml

# Chaque cible est relative au répertoire où le trigger a été trouvé.
targets:
  - id: node_modules
    pattern: node_modules
    kind: directory
    risk: safe
    category: dependencies
    description: "Dépendances installées, régénérables via npm/yarn/pnpm install"

  - id: next_cache
    pattern: ".next"
    kind: directory
    risk: safe
    category: build-cache
    description: "Cache de build Next.js"

  - id: nuxt_cache
    pattern: ".nuxt"
    kind: directory
    risk: safe
    category: build-cache
    description: "Cache de build Nuxt.js"

  - id: dist
    pattern: dist
    kind: directory
    risk: review-recommended  # peut contenir des artefacts livrés intentionnellement
    category: build-cache
    description: "Répertoire de build — vérifier avant suppression, parfois commité intentionnellement"
```

### Champs et sémantique

| Champ | Type | Obligatoire | Notes |
|---|---|---|---|
| `ecosystem.id` | string (kebab/snake, unique) | oui | Clé de fusion bundled/utilisateur (voir §6) |
| `ecosystem.version` | u32 | oui | Permet une migration de schéma future sans casser les règles existantes |
| `triggers[].file` | string | au moins un trigger requis | Nom de fichier exact ou pattern glob simple (`*.csproj`) |
| `targets[].pattern` | string (glob relatif) | oui | Résolu relativement au dossier contenant le trigger |
| `targets[].risk` | `safe` \| `review-recommended` \| `high-risk` | oui | Voir doc 04 §2 pour la sémantique — `advanced` existe aussi au niveau domaine mais n'est jamais assigné par une règle d'écosystème Tier 1 bundlée (réservé aux plugins/Custom Cleanup) |
| `targets[].category` | enum `CleanupCategory` | oui | Utilisé pour le regroupement/filtrage UI |

## 4. Garde-fous non désactivables (deny-list codée en dur)

Indépendamment de toute règle chargée, le moteur **refuse catégoriquement** de proposer en cible les
chemins suivants, sans exception ni option de configuration :

```rust
const HARD_DENYLIST: &[&str] = &[
    ".git", ".hg", ".svn", ".jj",           // métadonnées de contrôle de version
    ".ssh", ".gnupg",                        // secrets utilisateur
];
```

Cette liste vit dans `wg-domain::services::rules_engine` et est appliquée **après** résolution des cibles
de toutes les règles (bundled et utilisateur) : même une règle utilisateur malveillante ou erronée ne peut
jamais faire apparaître `.git` comme candidat. C'est un test unitaire de non-régression permanent
(`rules_engine::tests::denylist_cannot_be_overridden`).

## 5. Algorithme de matching (résumé — voir `wg-domain::services::rules_engine`)

```rust
pub fn match_directory(
    dir: &Path,
    entries: &[EntryInfo],           // entrées déjà lues par l'infra (pas de nouvel I/O ici)
    rule_set: &RuleSet,
) -> Vec<EcosystemMatch> {
    rule_set.ecosystems.iter()
        .filter_map(|eco| {
            let trigger = eco.triggers.iter()
                .find(|t| entries.iter().any(|e| glob_match(&t.file, &e.name)))?;
            Some(EcosystemMatch {
                ecosystem_id: eco.id.clone(),
                root: dir.to_path_buf(),
                trigger_file: dir.join(&trigger.file),
                targets: eco.targets.clone(),
            })
        })
        .collect()
}
```

Points clés :
- **Aucun I/O supplémentaire** : le matching consomme les entrées déjà lues par le walker (une seule
  passe `readdir` par dossier, pas un `stat` par règle). Comme tout le reste du domaine, cette fonction ne
  transite que par l'abstraction du système de fichiers (`entries: &[EntryInfo]` fourni par l'appelant via
  `FileSystemPort`) — voir doc 02 §5 pour la formalisation complète de cette règle architecturale.
- **Cumul, pas exclusivité** : un dossier peut matcher plusieurs écosystèmes simultanément (monorepo
  Node+Rust) — voir doc 01 §5. Chaque `EcosystemMatch` est traité indépendamment.
- **Résolution de conflit "prudence maximale"** : si deux cibles résolues (de la même règle ou de règles
  différentes) pointent vers un chemin strictement identique avec des niveaux de risque différents, le
  niveau le plus restrictif l'emporte (`HighRisk` > `Advanced` > `ReviewRecommended` > `Safe`).

## 6. Chargement et fusion des règles (`wg-infra-rules`)

```mermaid
flowchart LR
    Bundled["Règles embarquées\n(include_str! rules/ecosystems/*.yaml\ncompilées dans le binaire)"]
    UserDir["Règles utilisateur\n(~/.config/workspace-guardian/rules/\nou %APPDATA%/.../rules/)"]
    Loader["YamlRulesRepository::load_rule_set()\n(serde_yaml)"]
    Merge["Fusion par id d'écosystème\n(utilisateur écrase bundled si même id,\nsinon s'ajoute)"]
    Validate["Validation + garde-fous\n(schéma + HARD_DENYLIST)"]
    RuleSet["RuleSet (type du domaine)"]

    Bundled --> Loader
    UserDir --> Loader
    Loader --> Merge --> Validate --> RuleSet
```

- Les règles embarquées garantissent un fonctionnement complet **sans aucune configuration** dès la
  première installation.
- Un utilisateur (ou un contributeur qui teste un nouvel écosystème) peut déposer un fichier
  `mon-ecosystem.yaml` dans son répertoire de configuration : il est fusionné au démarrage, ou à chaud via
  la commande "Recharger les règles" (`RulesRepositoryPort::reload`), sans redémarrer l'application.
- Un fichier `rules/schema/ecosystem-rule.schema.json` (JSON Schema, applicable à du YAML une fois
  désérialisé en modèle de données générique) permet à `xtask validate-rules-schema` de vérifier la
  validité de toute règle (bundled ou exemple fourni dans la doc) en CI, et sert de base à une validation
  "à chaud" avec message d'erreur clair si un utilisateur dépose un YAML malformé (dégradation : la règle
  invalide est ignorée avec un avertissement, elle ne bloque jamais le chargement des autres règles).
- Le domaine (`wg-domain`) ne connaît que le type `RuleSet` — **jamais** le fait que le format source soit
  YAML. `RulesRepositoryPort` est le seul point de contact, ce qui permettrait de remplacer YAML par un
  autre format demain sans toucher à `wg-domain` ni `wg-application` (Dependency Inversion, doc 02 §3).

## 7. Détection heuristique (indépendante des écosystèmes)

Contrairement aux règles d'écosystème (déclenchées par un trigger file puis un pattern de cible),
les détecteurs heuristiques s'appliquent **fichier par fichier**, hors des zones déjà "prunées" par une
correspondance d'écosystème (voir doc 02 §4.2).

```yaml
# rules/heuristics/default.yaml

large_binary:
  min_size_mb: 200

old_log:
  min_age_days: 30
  extensions: [log, "log.1", "log.gz"]

archive:
  extensions: [zip, tar, "tar.gz", tgz, "7z", rar, xz, bz2]

video:
  extensions: [mp4, mkv, avi, mov, webm]

sqlite:
  enable_magic_bytes: true      # signature "SQLite format 3\0"

sql_dump:
  extensions: [sql]
  content_sniff_bytes: 4096      # recherche "CREATE TABLE"/"INSERT INTO" dans les premiers octets

iso_image:
  extensions: [iso]
  enable_magic_bytes: true       # signature CD001 à l'offset 0x8001

duplicate_detection:             # Phase 11 (docs/09-roadmap-v2.md, docs/adr/0010) — voir note ci-dessous
  enabled: false                 # désactivé par défaut : coût de lecture intégrale, jamais payé sans opt-in
  min_size_mb: 50
```

Les signatures (`enable_magic_bytes`) ne sont lues que pour un fichier déjà candidat à un détecteur par
son extension ou sa taille (`is_heuristic_candidate`) : un fichier qu'aucun détecteur ne retient n'est
jamais ouvert pendant le scan (docs/adr/0018, coût d'ouverture mesuré à 8-20 ms par fichier sous Windows).

Chaque détecteur (`wg-domain::services::heuristic_detectors::*`) implémente un trait commun :

```rust
pub trait HeuristicDetector: Send + Sync {
    fn id(&self) -> &'static str;
    /// Reçoit uniquement les métadonnées + un échantillon d'octets optionnel déjà lu par l'infra
    /// (le domaine ne fait jamais d'I/O lui-même — l'échantillon transite par FileSystemPort).
    fn detect(&self, entry: &EntryInfo, sample: Option<&[u8]>, thresholds: &HeuristicThresholds)
        -> Option<HeuristicMatch>;
}
```

Ajouter un nouveau détecteur heuristique (ex. "fichiers core dump") suit le même principe Ouvert/Fermé :
implémenter le trait, l'enregistrer dans le registre (`HeuristicRegistry`), sans modifier les détecteurs
existants. Le registre lui-même est construit une fois au démarrage (liste explicite dans
`wg-domain::services::heuristic_detectors::mod::default_registry()`), ce qui est un **compromis assumé** :
contrairement aux écosystèmes (purement déclaratifs), les heuristiques nécessitent de la logique
(sniffing de magic bytes, calculs d'âge) et restent donc du code Rust — mais rester dans le domaine, testé
unitairement sans I/O réel (les octets sont injectés en paramètre grâce à l'abstraction du système de
fichiers, doc 02 §5), pas dans l'infrastructure.

**Cas particulier : la détection de doublons par contenu (`duplicate_detection`, Phase 11) n'implémente pas
`HeuristicDetector`.** Chaque détecteur ci-dessus décide seul, à partir d'un unique fichier et d'un
échantillon borné — un doublon, lui, ne peut être identifié qu'en comparant un fichier à tous les autres,
une fois le parcours entièrement terminé (voir docs/adr/0010 pour le mécanisme d'agrégation dédié, propre à
chaque adaptateur `FileSystemPort`). Le principe "aucune I/O dans le domaine" reste respecté : `wg-domain`
n'expose que la configuration (`DuplicateDetectionConfig`) et le type de résultat
(`CandidateOrigin::DuplicateContent`), jamais la lecture de fichier ni le calcul de hash lui-même, qui
restent confinés à `wg-infra-fs`/`wg-testkit`.

## 8. Écosystèmes couverts nativement en v1

| Écosystème | Trigger(s) | Cibles principales |
|---|---|---|
| Node.js / JS / TS | `package.json`, `pnpm-lock.yaml` | `node_modules`, `.next`, `.nuxt`, `dist` (review-recommended) |
| Rust | `Cargo.toml` | `target` |
| Python | `requirements.txt`, `pyproject.toml`, `Pipfile` | `__pycache__`, `.pytest_cache`, `venv`, `.venv`, `env` |
| PHP | `composer.json` | `vendor` |
| Dart / Flutter | `pubspec.yaml` | `build`, `.dart_tool` |
| Go | `go.mod` | `bin` (review-recommended), `vendor` (review-recommended) |
| Java (Maven) | `pom.xml` | `target` |
| Java (Gradle) | `build.gradle`, `build.gradle.kts` | `build`, `.gradle` |
| .NET | `*.csproj`, `*.sln` | `bin`, `obj` |
| Ruby | `Gemfile` | `vendor/bundle`, `.bundle` |
| C/C++ (CMake) | `CMakeLists.txt` | `build`, `compile_commands.json` |

Chacun fait l'objet d'un fichier `rules/ecosystems/<id>.yaml` livré par défaut et d'un test d'intégration
dédié (fixture minimale) — voir doc 07.

## 9. Ce que le moteur de règles ne fait jamais

- Il ne supprime rien : il ne fait que produire des `EcosystemMatch` → `CleanupCandidate` avec un niveau de
  risque et de confiance ; la décision reste entièrement humaine (doc 02 §9).
- Il n'exécute jamais de commande externe (pas de `npm`, `cargo clean`, etc.) — Workspace Guardian raisonne
  uniquement sur le système de fichiers, jamais sur les gestionnaires de paquets eux-mêmes, pour rester
  simple, prévisible et sans dépendance sur la présence d'un outil tiers installé.
- Il ne descend jamais dans un dossier du `HARD_DENYLIST`, ni dans un dossier déjà reconnu comme cible
  d'une règle (pruning, doc 02 §4.2).
- Il n'accède **jamais directement** au disque : toute lecture (liste des fichiers d'un dossier,
  échantillon d'octets pour le sniffing) transite par `FileSystemPort` (doc 02 §5, doc 04 §7), ce qui rend
  le moteur de règles et les détecteurs heuristiques testables à 100 % avec un système de fichiers en
  mémoire, sans écrire un seul fichier temporaire réel.
