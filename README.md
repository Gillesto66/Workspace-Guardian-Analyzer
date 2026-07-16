# Workspace Guardian Analyser

Logiciel desktop multiplateforme (Windows, Linux, macOS) qui analyse les workspaces de développeurs et
propose un nettoyage sécurisé basé sur une détection **contextuelle** — jamais aveugle — des artefacts
régénérables (dépendances, caches de build, environnements virtuels) et des fichiers volumineux
suspects (archives, vidéos, logs, bases SQLite, dumps SQL, ISO, gros binaires).

> **Statut : v1.0.0 — Phases 0 à 8 implémentées** (Fondations, Moteur de scan MVP, Règles contextuelles,
> Heuristiques, Pipeline complet & rapports, Interface Tauri v2 + React, Suppression sécurisée,
> Performance & robustesse, Polish & release). Workspace Cargo réel, compilable et testé
> (`cargo test --workspace` : 150 tests verts) plus une application desktop fonctionnelle (`apps/desktop`,
> Tauri v2 + React 19 + TypeScript strict, `npm run build`/`tsc`/`eslint` (dont `jsx-a11y`)/`vitest`/
> `playwright` verts) : `wg-domain`, `wg-testkit`, `wg-infra-rules`, `wg-infra-fs`, `wg-infra-report`,
> `wg-infra-history`, `wg-infra-trash` (corbeille système via la crate `trash`), `wg-infra-config`
> (configuration JSON, favoris/exclusions), `wg-infra-checkpoint` (reprise après interruption),
> `wg-application` (Use Cases complets dont `ExecuteCleanupUseCase` avec re-vérification d'état et revue
> individuelle obligatoire, `ResumeScanUseCase`), `wg-cli` (`wg scan [--resume]`, `wg report`, `wg clean`),
> et l'app desktop (Dashboard, Scanner en direct, Results virtualisé, Cleanup avec revue individuelle,
> History, Reports avec graphiques, Settings avec thème + langue FR/EN). Deux écarts assumés et documentés
> par rapport aux jalons du doc 06 restent listés en bas de cette section et dans le tag `v1.0.0` —
> voir [docs/06-roadmap.md](docs/06-roadmap.md) pour le détail phase par phase.

## Pour commencer

- **Vous découvrez le projet** : [docs/guides/getting-started.md](docs/guides/getting-started.md)
  (télécharger un installeur, construire depuis les sources, ou utiliser le CLI seul).
- **Vous voulez publier ce dépôt sur GitHub** : [setup.md](setup.md) (commandes exactes, rien n'est exécuté
  automatiquement).
- **Vous voulez l'état de santé du projet** : [docs/audit-v1.0.md](docs/audit-v1.0.md) (sécurité, qualité de
  code, tests, performance, accessibilité — chaque affirmation adossée à une commande exécutée).
- **Vous voulez savoir ce qui est prévu ensuite** : [docs/09-roadmap-v2.md](docs/09-roadmap-v2.md).

## Documents de conception

| # | Document | Contenu |
|---|---|---|
| 00 | [docs/00-analyse-besoin.md](docs/00-analyse-besoin.md) | Vision, utilisateurs cibles, périmètre, contraintes non-fonctionnelles, définition du succès |
| 01 | [docs/01-risques-cas-limites.md](docs/01-risques-cas-limites.md) | Liens symboliques, permissions, FS réseau, fichiers verrouillés, faux positifs, performance, annulation/reprise, sécurité de suppression, portabilité |
| 02 | [docs/02-architecture.md](docs/02-architecture.md) | Clean Architecture, SOLID, composition root, moteur de scan (streaming/pruning), communication Tauri↔React, sécurité de suppression |
| 03 | [docs/03-arborescence.md](docs/03-arborescence.md) | Arborescence complète du projet (crates Rust, app Tauri/React, rules/, tests/, xtask/, CI) |
| 04 | [docs/04-modele-donnees.md](docs/04-modele-donnees.md) | Entités, value objects, ports (traits), flux d'événements `ScanEvent`, historique |
| 05 | [docs/05-moteur-regles.md](docs/05-moteur-regles.md) | Spécification du moteur de règles contextuelles (trigger files → cibles), garde-fous, extensibilité Tier 1 (TOML) / Tier 2 (WASM, v2+) |
| 06 | [docs/06-roadmap.md](docs/06-roadmap.md) | 9 phases, jalons mesurables, ~26 semaines jusqu'à v1.0 |
| 07 | [docs/07-tests-acceptation.md](docs/07-tests-acceptation.md) | Pyramide de tests, critères d'acceptation chiffrés, Definition of Done |
| 08 | [docs/08-dependances.md](docs/08-dependances.md) | Liste des dépendances Rust/frontend et justification de chacune |
| 09 | [docs/09-roadmap-v2.md](docs/09-roadmap-v2.md) | Proposition de roadmap V2 : plugins WASM, personnalisation, déduplication, mode agent CI, sync multi-machine |

Décisions d'architecture détaillées formalisées en ADR dans [docs/adr/](docs/adr/) (0001 à 0008).

## Règles d'écosystème fournies par défaut

Le dossier [rules/](rules/) contient les règles déclaratives (**YAML**) couvrant nativement : Node.js,
Rust, Python, PHP, Dart/Flutter, Go, Java (Maven & Gradle), .NET, Ruby, C/C++ (CMake) — voir
[docs/05-moteur-regles.md §8](docs/05-moteur-regles.md#8-écosystèmes-couverts-nativement-en-v1) pour le
détail trigger → cibles de chacun, et [docs/guides/authoring-ecosystem-rules.md](docs/guides/authoring-ecosystem-rules.md)
pour le guide d'ajout d'un nouvel écosystème sans toucher au cœur de l'application.

## Synthèse des décisions clés

1. **Architecture** : Clean Architecture stricte via crates Cargo séparées (`wg-domain` sans aucune
   dépendance I/O, `wg-application` orchestre via des ports, `wg-infra-*` implémente ces ports). La même
   composition (Use Cases) est réutilisée par un binaire CLI headless (`wg-cli`) et par l'app Tauri —
   garantit que le moteur est testable et utilisable sans jamais démarrer l'UI.
2. **Pas d'arbre en mémoire** : le moteur produit un flux d'événements (`ScanEvent`) consommé au fil de
   l'eau ; seuls des agrégats bornés (candidats, statistiques) sont conservés. L'arbre affiché en UI est
   reconstruit à la demande (lazy), jamais matérialisé intégralement — c'est la réponse directe à
   l'exigence "aucun chargement complet en mémoire" sur des workspaces de plusieurs millions de fichiers.
3. **Pruning** : dès qu'un dossier est reconnu comme cible d'une règle (ex. `node_modules`), l'analyse
   sémantique s'arrête à cette frontière ; seul un calcul de taille agrégée rapide et parallélisé continue.
4. **Extensibilité** : ajouter un écosystème = ajouter un fichier **YAML** déclaratif dans
   `rules/ecosystems/`, sans recompiler ni modifier le cœur. Un garde-fou codé en dur (`.git`, `.hg`,
   `.svn`, `.jj`, `.ssh`, `.gnupg`) ne peut jamais être contourné par une règle, bundled ou utilisateur.
5. **Abstraction du système de fichiers** : `wg-domain`/`wg-application` n'accèdent jamais directement au
   disque — tout passe par `FileSystemPort`/`TrashPort`, avec trois adaptateurs interchangeables :
   `RealFileSystem` (production), `InMemoryFileSystem` (tests, crate `wg-testkit`), et
   `DryRunFileSystemDecorator` (simule les écritures sans jamais les exécuter). Le mode dry-run devient un
   choix de câblage dans la composition root, pas une branche conditionnelle dispersée dans le code métier
   — voir doc 02 §4.6 et doc 04 §7.
6. **Tests de performance automatisés** : quatre presets de workspaces synthétiques nommés (`small` 10k,
   `medium` 100k, `large` 1M, `xlarge` 10M entrées), générés via `wg-testkit`/`xtask generate-fixtures`,
   benchmarkés à chaque évolution (`xtask bench-scan`) et comparés à des baselines versionnés
   (`perf/baselines/*.json`) — toute régression > 10 % fait échouer la CI. Voir doc 07 §4.
7. **Zéro suppression automatique** : chaque suppression passe par un écran de validation explicite avec
   revue individuelle obligatoire pour tout candidat classé `Caution`/`Manual`, une re-vérification d'état
   juste avant l'action, et un passage par la corbeille système quand elle est disponible.
8. **Roadmap** : 9 phases (Fondations → Scan MVP → Règles contextuelles → Heuristiques → Pipeline &
   rapports → UI Tauri/React → Suppression sécurisée → Performance & robustesse → Polish & release),
   chacune avec un jalon vérifiable, pas une impression subjective de "terminé". L'abstraction FS et les
   presets de performance sont désormais posés dès la **Phase 0** (fondations), pas ajoutés a posteriori.

## État d'implémentation

- **Phase 0 (Fondations)** : workspace Cargo, `wg-domain` (zéro dépendance I/O, vérifié par `cargo tree` et
  `xtask check-fs-boundary`), `wg-testkit` (`InMemoryFileSystem`, fixtures synthétiques seedables,
  presets `small`/`medium`/`large`/`xlarge`), `wg-infra-rules` (chargeur YAML minimal + validation),
  `xtask` (`check-fs-boundary`, `generate-fixtures`, `validate-rules-schema`, `bench-scan`), CI
  (`ci.yml`), ADR 0001-0006. ✅
- **Phase 1 (Moteur de scan MVP)** : `wg-infra-fs::RealFileSystem` (`ignore::WalkParallel` + Rayon,
  détection réseau/rotatif, annulation < 200 ms), `DryRunFileSystemDecorator`, `wg-cli scan <path>`,
  premier baseline de performance (`perf/baselines/windows-latest.json`), suite de tests d'intégration
  (`tests/integration/`) : parité `RealFileSystem`/`InMemoryFileSystem`, annulation, dry-run, boucle de
  symlink, permission refusée. ✅
- **Phase 2 (Règles contextuelles)** : `wg-domain::services::rules_engine` (`match_directory`,
  `HARD_DENYLIST` non contournable — testé par `denylist_cannot_be_overridden`), `wg-infra-rules` (11
  règles bundled embarquées + surcouche utilisateur fusionnée par id + rechargement à chaud à chaque scan),
  pruning intégré au walker (`RealFileSystem`/`InMemoryFileSystem` restent substituables), classification
  réelle des candidats (risk/catégorie/origine) exposée par `wg-cli scan`, fixtures golden-file pour les 11
  écosystèmes (`tests/fixtures/ecosystems/`, `tests/integration/ecosystem_fixtures_golden.rs`), guide
  [docs/guides/authoring-ecosystem-rules.md](docs/guides/authoring-ecosystem-rules.md). ✅
- **Phase 3 (Heuristiques)** : `wg-domain::services::heuristic_detectors` — trait `HeuristicDetector` +
  7 détecteurs (`sqlite`, `iso_image`, `sql_dump`, `archive`, `video`, `old_log`, `large_binary`),
  priorité "premier match gagne", sniffing de magic bytes (signature SQLite en tête de fichier, signature
  ISO 9660 `CD001` à l'offset `0x8001`) dimensionné au strict nécessaire par fichier
  (`required_sample_size`, jamais une lecture aveugle). Seuils dans `HeuristicThresholds`, chargés depuis
  `rules/heuristics/default.yaml` + surcouche utilisateur (`wg-infra-rules`), intégrés au walker
  (`RealFileSystem` et `InMemoryFileSystem`) pour tout fichier non déjà pruné par une règle d'écosystème.
  Jeu de fixtures labellisées avec pièges explicites (`.iso` renommé `.txt`, `.log` qui est en réalité une
  base SQLite) ; seuil modifiable via configuration sans recompilation, prouvé par un test d'intégration
  dédié (`tests/integration/heuristic_threshold_configuration.rs`). ✅
- **Phase 4 (Pipeline complet & rapports)** : `wg-infra-report` — export JSON (sérialisation directe),
  CSV (RFC 4180 fait main), HTML autonome (`askama`, un seul fichier ouvrable hors ligne), les 3 formats
  validés par golden files sur un jeu de candidats fixe. `wg-infra-history` — persistance JSON Lines de
  `CleanupHistoryEntry` (`disk_usage_before`/`disk_usage_after` portent la comparaison avant/après),
  résiliente à une ligne corrompue, écritures concurrentes sérialisées. `wg-application::GenerateReportUseCase`
  complète le pipeline Scan → Analyse → Agrégation → Classification → Rapport ; `wg-cli report <path>
  --format json|csv|html [--output <file>]`. Un cycle complet dry-run (scan → rapport) ne produit aucune
  écriture/suppression disque, prouvé à la fois par construction (les Use Cases du pipeline n'acceptent
  aucun `TrashPort`) et à l'exécution (`tests/integration/dry_run_pipeline_to_report.rs`, qui sollicite en
  plus explicitement le seul `TrashPort` atteignable en dry-run, `DryRunFileSystemDecorator`, et vérifie
  que les fichiers réels restent intacts). ✅
- **Phase 5 (Interface Tauri v2 + React)** : application `apps/desktop` complète — Dashboard (sélection de
  dossier par glisser-déposer réel ou boîte de dialogue native), Scanner (progression en direct via un
  pont d'événements Tauri coalescé sur ~150 ms, `apps/desktop/src-tauri/src/events/scan_event_bridge.rs`),
  Results (table virtualisée `@tanstack/react-table` + `@tanstack/react-virtual`, filtres, favoris,
  exclusions permanentes), History (JSON Lines via `wg-infra-history`), Reports (export JSON/CSV/HTML +
  graphique de répartition par catégorie, `recharts`), Settings (exclusions, favoris, thème clair/sombre/
  système). TypeScript strict, `eslint`/`prettier` propres, code-splitting par route (le bundle initial
  passe de ~880 Ko à ~365 Ko après séparation des routes Results/Reports/History/Settings). Écart assumé
  vs. les maquettes (`/maquette`, uniquement en mode sombre et couvrant 4 des 7 écrans) : le mode clair est
  dérivé des jetons "inverse-*" du mode sombre (Material Design 3), et les écrans Reports/History dédiés
  sont extrapolés à partir du même design system, faute de maquette de référence — décision actée avec
  l'utilisateur avant implémentation. ✅
- **Phase 6 (Suppression sécurisée)** : `wg-infra-trash::SystemTrash` (corbeille système réelle via la
  crate `trash`, testée par de vrais déplacements vers la Corbeille Windows ; `delete_permanently` en
  repli direct). `wg-application::ExecuteCleanupUseCase` : re-vérification d'état juste avant suppression
  (taille/mtime pour les fichiers, existence/type pour les répertoires — `metadata()` ne fournit pas la
  taille agrégée récursive d'un dossier), retrait automatique des candidats modifiés depuis le scan
  (`SkippedStateChanged`), refus des chemins `HARD_DENYLIST` en défense en profondeur, revue individuelle
  obligatoire pour tout candidat `Caution`/`Manual` (refusé sans elle), traitement candidat par candidat
  pour qu'un échec n'affecte jamais le reste du lot, journalisation systématique via
  `HistoryRepositoryPort`. Écran Cleanup (modale de confirmation + étape de revue individuelle) et
  commande `wg clean [--yes] [--include-caution] [--include-manual]`. ✅
- **Phase 7 (Performance et robustesse)** : reprise après interruption construite de bout en bout —
  `ScanCheckpointRepositoryPort`/`wg-infra-checkpoint` (état éphémère, un fichier JSON par combinaison de
  racines), `ScanOptions.enable_checkpointing`/`resume` (opt-in, défaut inchangé), parcours par bucket
  dans `RealFileSystem` (`docs/adr/0008-checkpoint-resume-strategy.md` — chaque sous-dossier de premier
  niveau obtient son propre `WalkParallel`, seul signal fiable de complétion qu'`ignore` puisse fournir),
  `ResumeScanUseCase`, persistance immédiate de chaque checkpoint (jamais en fin de scan), test déterministe
  d'injection de panne (`tests/integration/cancellation_and_resume.rs`) prouvant qu'aucun sous-arbre n'est
  jamais ni omis ni recompté à travers une interruption + reprise, avec une variante `#[ignore]` sur le
  preset `xlarge` réservée au nightly. `xtask bench-scan` étendu : plusieurs presets en un seul appel,
  historique de baseline append-only (`perf/baselines/*.json` passe d'un objet unique à un tableau, jamais
  écrasé), `--dhat` (profilage mémoire portable, feature `dhat-heap`), `--network-latency-micros`
  (simulation de charge réseau via la latence déjà injectable d'`InMemoryFileSystem`, sans partage SMB/NFS
  réel). Nouveau workflow CI `bench.yml` étendu (small/medium/large à chaque PR touchant le moteur,
  xlarge + test de reprise + profil dhat en nightly). ✅ — avec deux écarts assumés au jalon du doc 06,
  disclosed plutôt que masqués :
  - L'historique de baseline ne couvre pas "6 exécutions significatives, une par phase depuis la Phase 1" :
    le dépôt n'a été committé qu'à l'entrée en Phase 7, donc aucune mesure historique réelle des Phases 1-6
    n'existe à reconstruire honnêtement — voir `perf/README.md` "Historique rétroactif".
  - Le plafond mémoire "indépendant du nombre de fichiers" ne peut pas se vérifier sur `peak_memory_bytes`
    (mesure le double de test `InMemoryFileSystem`, proportionnel au preset par construction) — `--dhat`
    donne une mesure honnête de l'empreinte allouée par le moteur lui-même, documentée comme telle plutôt
    que masquée derrière un seul chiffre trompeur (voir `perf/README.md`).
- **Phase 8 (Polish, documentation, packaging & release v1.0)** : i18n FR/EN (`react-i18next`, dictionnaires
  statiques, choix persisté dans `localStorage` — jamais dans `AppConfig`, préférence purement UI) sur les
  écrans critiques (Scan, Scanner, Results, Cleanup, navigation) ; accessibilité clavier de base
  (`eslint-plugin-jsx-a11y` en fitness function mécanique — zéro erreur après correction des deux
  problèmes détectés : labels non associés dans `CleanupConfirmationDialog`, zone de dépôt cliquable sans
  équivalent clavier dans `ScanPage`, désormais un vrai `<button>`) ; audit de sécurité léger (`cargo-deny`
  installé et exécuté localement pour la première fois dans cet environnement, `npm audit` propre côté
  frontend — voir le détail juste en dessous ; revue de `SECURITY.md`/doc 01 §8/doc 02 §9, toujours exacts
  après les changements de Phase 7) ; `docs/guides/user-guide.md` (nouveau, installation/premier scan/
  niveaux de risque/restauration/reprise) ; `.github/workflows/release.yml` (nouveau, `tauri-action` sur
  tag `v*`, 3 OS, release GitHub en brouillon). ✅ — avec les écarts suivants, non simulés :
  - Installeurs **non signés** (aucun certificat de signature de code disponible) — avertissement OS
    attendu au premier lancement, documenté dans le guide utilisateur.
  - Installation/désinstallation testées réellement sur les 3 OS, et un testeur externe volontaire suivant
    le guide d'ajout d'écosystème sans assistance : non réalisables en solo dans cet environnement.
- **Vérifié localement (Windows)** : `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace` (150 tests, dont le nouveau test d'injection de panne) sur les 13
  crates Rust (dont `apps/desktop/src-tauri` et `wg-infra-checkpoint`), `cargo run -p xtask --
  check-fs-boundary` ; côté frontend, `npx tsc --noEmit`, `npx eslint .` (0 erreur), `npx prettier --check .`,
  `npm run build`, `npx vitest run` (13 tests) et `npx playwright test` (parcours critique bout en bout)
  tous verts. Le pilotage E2E se fait contre le frontend seul avec le backend Tauri mocké
  (`docs/adr/0007-playwright-e2e-mocked-tauri-api.md`), pas via WebDriver natif. La matrice CI
  Linux/macOS (`ci.yml`/`bench.yml`/`release.yml`), la checklist QA manuelle de restauration depuis la
  corbeille par OS (docs/06 Phase 6), la checklist QA manuelle clavier (Tab/Maj+Tab/Entrée/Échap/Flèches
  sur les écrans critiques, au-delà de ce que `jsx-a11y` détecte mécaniquement) et le scénario manuel de
  bout en bout sur un poste réel avec centaines de projets (docs/06 Phase 5) restent des vérifications
  humaines/CI non reproductibles en solo dans cet environnement.
- **v1.0.0** : toutes les phases du doc 06 sont implémentées. Le dépôt n'avait jamais été committé avant
  cette release — voir la séquence de commits logiques par phase/sous-système et le tag annoté `v1.0.0`
  (checklist Definition of Done du doc 07 §6, écarts ci-dessus explicitement listés plutôt qu'omis).
