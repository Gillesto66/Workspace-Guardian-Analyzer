<p align="center"><img src="assets/brand/kit/logo/logo-600.png" alt="Workspace Guardian" width="360"></p>

# Workspace Guardian Analyser

Logiciel desktop multiplateforme (Windows, Linux, macOS) qui analyse les workspaces de développeurs et
propose un nettoyage sécurisé basé sur une détection **contextuelle** — jamais aveugle — des artefacts
régénérables (dépendances, caches de build, environnements virtuels) et des fichiers volumineux
suspects (archives, vidéos, logs, bases SQLite, dumps SQL, ISO, gros binaires).

> **Statut : v2.0.1 — Phases 0 à 16 implémentées.** La v1.0 (Phases 0-8, voir
> [docs/06-roadmap.md](docs/06-roadmap.md)) livre les fondations : moteur de scan, règles contextuelles,
> heuristiques, rapports/historique, interface Tauri v2 + React, suppression sécurisée, performance à
> grande échelle avec reprise après interruption, i18n FR/EN de base. La v2.0 (Phases 9-16, voir
> [docs/09-roadmap-v2.md](docs/09-roadmap-v2.md)) ajoute : plugins WASM Tier 2 sandboxés, personnalisation
> (profils de scan, couleur d'accent, raccourcis clavier, modèles de rapport, notifications),
> déduplication par hash de contenu, un mode agent CLI pour CI (`wg audit`), la synchronisation
> multi-machine du profil utilisateur, une restauration guidée depuis l'historique ("Localiser dans la
> corbeille"), un tableau de bord multi-workspace, et le support de l'espagnol. Workspace Cargo réel,
> compilable et testé (`cargo test --workspace` : 211 tests verts, 1 ignoré — réservé au nightly `xlarge`)
> sur 12 crates Rust (`wg-domain`, `wg-testkit`, `wg-infra-rules`, `wg-infra-fs`, `wg-infra-report`,
> `wg-infra-history`, `wg-infra-trash`, `wg-infra-config`, `wg-infra-checkpoint`, `wg-plugin-wasm`,
> `wg-application`, `wg-cli`) plus une application desktop fonctionnelle (`apps/desktop`, Tauri v2 +
> React 19 + TypeScript strict, `npm run build`/`tsc`/`eslint`/`prettier`/`vitest` (28 tests) et
> `playwright` (8 parcours E2E) verts) : `wg-cli` expose `wg scan [--resume] [--enable-plugin <id>]`,
> `wg report`, `wg clean`, `wg audit` (Phase 12), `wg profile export|import` (Phase 13) ; l'app desktop
> ajoute un écran Workspaces (Phase 15) et étend Réglages (thème, couleur d'accent, raccourcis, profils de
> scan, modèle de rapport, notifications, plugins, langue FR/EN/ES) et Historique ("Localiser dans la
> corbeille", Phase 14). Écarts assumés et documentés listés en bas de cette section et dans les tags
> `v1.0.0`/`v2.0.0`/`v2.0.1` — voir [docs/06-roadmap.md](docs/06-roadmap.md) et
> [docs/09-roadmap-v2.md](docs/09-roadmap-v2.md) pour le détail phase par phase.

## Nouveau — Boîte à outils PC « Mon PC » (V4)

Workspace Guardian entretient aussi le poste lui-même, avec des **packs nommés par l'intention** :
Vérifier l'état de mon PC (score /100 + présentation animée), Libérer de l'espace (temporaires, caches
Windows, corbeille, caches de développement retéléchargeables), Accélérer mon PC, Protéger ma vie privée,
Réparer Windows, Personnaliser Windows, Gérer mes applications (désinstallation, démarrage, services).
Interface épurée, détail technique derrière « Voir les détails », chaque action journalisée et réversible,
une seule invite administrateur par action.

Tout est aussi disponible en invite de commande :

```text
powershell -ExecutionPolicy Bypass -File scripts\install-cli.ps1   # installe « wg » dans le PATH
wg packs        wg verifier        wg poids C:\dev        wg liberer --dev        wg memoire
wg reglages recommended --pack privacy        wg reparer run sfc-scan        wg journal
```

Documentation : [tutoriel](docs/guides/tutoriel-mon-pc.md) · [référence CLI](docs/guides/cli.md) ·
[spécification](docs/12-toolkit-pc.md) · [ADR 0017](docs/adr/0017-toolkit-pc.md) ·
[identité visuelle](docs/identite.md).

## Pour commencer

- **Vous découvrez le projet** : [docs/guides/getting-started.md](docs/guides/getting-started.md)
  (télécharger un installeur, construire depuis les sources, ou utiliser le CLI seul).
- **Vous voulez publier ce dépôt sur GitHub** : [setup.md](setup.md) (commandes exactes, rien n'est exécuté
  automatiquement).
- **Vous voulez l'état de santé du projet** : [docs/audit-v1.0.md](docs/audit-v1.0.md) (sécurité, qualité de
  code, tests, performance, accessibilité — chaque affirmation adossée à une commande exécutée ; couvre la
  v1.0, la v2.0 n'a pas encore d'audit dédié).
- **Vous voulez écrire un plugin WASM Tier 2** :
  [docs/guides/authoring-wasm-plugins.md](docs/guides/authoring-wasm-plugins.md).
- **Vous voulez ajouter un écosystème (Tier 1, déclaratif)** :
  [docs/guides/authoring-ecosystem-rules.md](docs/guides/authoring-ecosystem-rules.md).
- **Vous voulez savoir ce qui est prévu ensuite** : la section "Au-delà de la V2" de
  [docs/09-roadmap-v2.md](docs/09-roadmap-v2.md).

## Documents de conception

| # | Document | Contenu |
|---|---|---|
| 00 | [docs/00-analyse-besoin.md](docs/00-analyse-besoin.md) | Vision, utilisateurs cibles, périmètre, contraintes non-fonctionnelles, définition du succès |
| 01 | [docs/01-risques-cas-limites.md](docs/01-risques-cas-limites.md) | Liens symboliques, permissions, FS réseau, fichiers verrouillés, faux positifs, performance, annulation/reprise, sécurité de suppression, portabilité |
| 02 | [docs/02-architecture.md](docs/02-architecture.md) | Clean Architecture, SOLID, composition root, moteur de scan (streaming/pruning), communication Tauri↔React, sécurité de suppression |
| 03 | [docs/03-arborescence.md](docs/03-arborescence.md) | Arborescence complète du projet (crates Rust, app Tauri/React, rules/, tests/, xtask/, CI) |
| 04 | [docs/04-modele-donnees.md](docs/04-modele-donnees.md) | Entités, value objects, ports (traits), flux d'événements `ScanEvent`, historique |
| 05 | [docs/05-moteur-regles.md](docs/05-moteur-regles.md) | Spécification du moteur de règles contextuelles (trigger files → cibles), garde-fous, extensibilité Tier 1 (YAML) / Tier 2 (WASM) |
| 06 | [docs/06-roadmap.md](docs/06-roadmap.md) | 9 phases de la v1.0, jalons mesurables |
| 07 | [docs/07-tests-acceptation.md](docs/07-tests-acceptation.md) | Pyramide de tests, critères d'acceptation chiffrés, Definition of Done |
| 08 | [docs/08-dependances.md](docs/08-dependances.md) | Liste des dépendances Rust/frontend et justification de chacune |
| 12 | [docs/12-toolkit-pc.md](docs/12-toolkit-pc.md) | Boîte à outils PC : packs d'actions, correspondance Wintoys, notation de santé, sécurité, vérification |
| 09 | [docs/09-roadmap-v2.md](docs/09-roadmap-v2.md) | Roadmap V2 : Phases 9 à 16 (plugins WASM, personnalisation, déduplication, mode agent CI, sync multi-machine, restauration guidée, tableau de bord, espagnol) |

Décisions d'architecture détaillées formalisées en ADR dans [docs/adr/](docs/adr/) (0001 à 0013 : 0001-0008
pour la v1.0 ; 0009 sandbox des plugins WASM, 0010 déduplication par hash, 0011 intégrité/portée de la
synchronisation de profil, 0012 capacité de localisation en corbeille par OS, 0013 source de données et
navigation du tableau de bord, pour la v2.0).

## Règles d'écosystème fournies par défaut

Le dossier [rules/](rules/) contient les règles déclaratives (**YAML**, Tier 1) couvrant nativement :
Node.js, Rust, Python, PHP, Dart/Flutter, Go, Java (Maven & Gradle), .NET, Ruby, C/C++ (CMake) — voir
[docs/05-moteur-regles.md §8](docs/05-moteur-regles.md#8-écosystèmes-couverts-nativement-en-v1) pour le
détail trigger → cibles de chacun, et [docs/guides/authoring-ecosystem-rules.md](docs/guides/authoring-ecosystem-rules.md)
pour le guide d'ajout d'un nouvel écosystème sans toucher au cœur de l'application. Depuis la v2.0, un
**Tier 2** (crate `wg-plugin-wasm`) permet en plus d'exécuter des modules WASM sandboxés pour des cas que le
Tier 1 déclaratif ne peut pas exprimer (ex. règles conditionnelles inter-fichiers) — voir
[docs/guides/authoring-wasm-plugins.md](docs/guides/authoring-wasm-plugins.md) et
[docs/adr/0009-wasm-plugin-tier-and-sandbox-boundary.md](docs/adr/0009-wasm-plugin-tier-and-sandbox-boundary.md).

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
   `rules/ecosystems/`, sans recompiler ni modifier le cœur (Tier 1). Pour un cas que le déclaratif ne peut
   pas exprimer, un plugin **WASM** sandboxé (Tier 2, v2.0) reste confiné à un adaptateur d'infrastructure
   dédié (`wg-plugin-wasm`), jamais un accès direct depuis `wg-domain`/`wg-application`. Un garde-fou codé
   en dur (`.git`, `.hg`, `.svn`, `.jj`, `.ssh`, `.gnupg`) ne peut jamais être contourné par une règle,
   bundled, utilisateur, ou plugin.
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
   revue individuelle obligatoire pour tout candidat classé `ReviewRecommended`/`Advanced`/`HighRisk`
   (4 niveaux depuis la V3, voir [docs/adr/0014-risk-level-four-tiers.md](docs/adr/0014-risk-level-four-tiers.md)),
   une re-vérification d'état
   juste avant l'action, et un passage par la corbeille système quand elle est disponible. Le mode agent CLI
   (`wg audit`, Phase 12) reste un **audit**, jamais un nettoyage automatisé, même en contexte CI.
8. **Sandbox WASM sans compromis** (v2.0, ADR 0009) : `Linker` vide (aucune fonction hôte importable — un
   module qui tente WASI ou tout import échoue à l'instanciation, jamais à l'exécution avec un accès réel),
   fuel borné par appel (10 000 000 unités) et mémoire linéaire plafonnée (64 Mio) via `StoreLimits`. Un
   plugin qui déclenche un trap (fuel épuisé, accès mémoire hors bornes) n'affecte jamais le reste du scan.
9. **Personnalisation additive, jamais au détriment de la sécurité** (v2.0) : chaque option ajoutée
   (profils de scan, couleur d'accent, raccourcis, modèle de rapport, notifications) a une valeur par
   défaut sûre et n'a jamais accès à abaisser un niveau de risque déclaré par une règle — la seule
   personnalisation qui retire un chemin du scan reste l'exclusion permanente (déjà en v1.0), jamais un
   mensonge sur son niveau de risque. `AppConfig` grandit uniquement par champs additifs à valeur par
   défaut (jamais de champ retiré), cohérent avec le principe déjà posé pour `ScanOptions` en Phase 7.
10. **Intégrité, pas cryptographie, pour la sync de profil** (v2.0, ADR 0011) : `SyncedProfile` porte un
    hash BLAKE3 qui détecte la corruption accidentelle d'un fichier d'export, jamais une signature PKI
    garantissant la provenance — un profil d'une version future incompatible ou dont le hash ne correspond
    pas est rejeté avec un message clair, jamais partiellement appliqué.
11. **Capacité par OS honnêtement documentée, jamais un échec silencieux** (v2.0, ADR 0012) : localiser un
    élément précis dans la corbeille système est fiable sur Windows/Linux (`trash::os_limited`) mais
    n'existe tout simplement pas comme capacité sur macOS pour la version de crate utilisée — le repli
    (ouvrir la racine de la corbeille avec un message explicite) est un choix documenté, pas une lacune
    cachée.
12. **Roadmap** : 16 phases au total (9 en v1.0, 7 en v2.0 — Phase 9/10 et 12/13 et 14/15 regroupées pour
    la planification), chacune avec un jalon vérifiable, pas une impression subjective de "terminé".

## État d'implémentation

### v1.0 (Phases 0 à 8)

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
  (`required_sample_size`, jamais une lecture aveugle : seuls les fichiers déjà candidats par extension ou
  taille sont ouverts, docs/adr/0018). Seuils dans `HeuristicThresholds`, chargés depuis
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
  aucun `TrashPort`) et à l'exécution (`tests/integration/dry_run_pipeline_to_report.rs`). ✅
- **Phase 5 (Interface Tauri v2 + React)** : application `apps/desktop` complète — Dashboard, Scanner
  (progression en direct via un pont d'événements Tauri coalescé sur ~150 ms), Results (table virtualisée
  `@tanstack/react-table` + `@tanstack/react-virtual`, filtres, favoris, exclusions permanentes), History
  (JSON Lines via `wg-infra-history`), Reports (export JSON/CSV/HTML + graphique de répartition par
  catégorie, `recharts`), Settings (exclusions, favoris, thème clair/sombre/système). TypeScript strict,
  `eslint`/`prettier` propres, code-splitting par route. ✅
- **Phase 6 (Suppression sécurisée)** : `wg-infra-trash::SystemTrash` (corbeille système réelle via la
  crate `trash`, testée par de vrais déplacements vers la Corbeille Windows ; `delete_permanently` en
  repli direct). `wg-application::ExecuteCleanupUseCase` : re-vérification d'état juste avant suppression,
  retrait automatique des candidats modifiés depuis le scan (`SkippedStateChanged`), refus des chemins
  `HARD_DENYLIST` en défense en profondeur, revue individuelle obligatoire pour tout candidat
  `ReviewRecommended`/`Advanced`/`HighRisk`, traitement candidat par candidat, journalisation systématique
  via `HistoryRepositoryPort`. Écran Cleanup et commande
  `wg clean [--yes] [--include-review-recommended] [--include-advanced] [--include-high-risk]`. ✅
- **Phase 7 (Performance et robustesse)** : reprise après interruption construite de bout en bout —
  `ScanCheckpointRepositoryPort`/`wg-infra-checkpoint`, `ScanOptions.enable_checkpointing`/`resume`
  (opt-in), parcours par bucket dans `RealFileSystem` (docs/adr/0008), `ResumeScanUseCase`, test
  déterministe d'injection de panne (`tests/integration/cancellation_and_resume.rs`), `xtask bench-scan`
  étendu (baseline append-only, `--dhat`, `--network-latency-micros`), workflow CI `bench.yml`. ✅
- **Phase 8 (Polish, documentation, packaging & release v1.0)** : i18n FR/EN (`react-i18next`), accessibilité
  clavier de base (`eslint-plugin-jsx-a11y`), audit de sécurité léger (`cargo-deny`, `npm audit`),
  [docs/guides/user-guide.md](docs/guides/user-guide.md), `.github/workflows/release.yml`
  (`tauri-action` sur tag `v*`, 3 OS). ✅

Détail complet des jalons, écarts assumés (baseline de performance rétroactive, installeurs non signés,
tests multi-OS non reproductibles en solo) et Definition of Done : voir [docs/06-roadmap.md](docs/06-roadmap.md),
[docs/audit-v1.0.md](docs/audit-v1.0.md) et le tag annoté `v1.0.0`.

### v2.0 (Phases 9 à 16)

- **Phase 9 (Tier 2 du moteur de règles : plugins WASM)** : nouvelle crate `wg-plugin-wasm` — charge et
  exécute des modules WASM implémentant un ABI minimal (`detect`/`alloc`/export `memory`) via `wasmtime`,
  derrière un nouveau `PluginDetectorPort` (`wg-domain::ports::plugin_detector_port`). Sandbox sans
  compromis : `Linker` vide (tout import, y compris WASI, échoue à l'instanciation), fuel borné par appel
  (10 000 000 unités) et mémoire linéaire plafonnée (64 Mio) via `StoreLimits` — un trap n'affecte jamais
  le reste du scan. Plugin de démonstration
  ([examples/wg-plugin-demo-monorepo](examples/wg-plugin-demo-monorepo)) détectant la co-présence de
  `package.json`/`Cargo.toml` (monorepo Node+Rust), un cas que le Tier 1 déclaratif ne peut pas exprimer,
  testé en intégration (`tests/integration/plugin_tier2_detection.rs`). Activation opt-in par
  `AppConfig.enabled_plugins` (vide par défaut) et via `wg scan --enable-plugin <id>`/écran Réglages, où
  chaque plugin affiche un badge "non vérifié" — `PluginDescriptor.verified` est toujours `false` en
  l'absence de toute infrastructure de signature/provenance, ce qui reste explicitement hors périmètre de
  la v2.0. `xtask check-fs-boundary` reste vert. ✅
- **Phase 10 (Personnalisation)** : profils de scan nommés et réutilisables (`ScanProfile`,
  `ManageScanProfilesUseCase`, testés pour produire un résultat identique à la saisie manuelle des mêmes
  options), couleur d'accent validée pour le contraste WCAG AA, raccourcis clavier configurables sur les
  écrans critiques, modèles de rapport personnalisables (en-tête/pied de page HTML injectable,
  `ReportBranding`, `generate_html_with_branding` additif à `ReportGeneratorPort`), notifications de fin de
  scan (bureau, son) jamais obligatoires. Ajustement du niveau de risque par règle explicitement exclu du
  périmètre (irait à l'encontre de "sécurité avant fonctionnalité"). ✅
- **Phase 11 (Détection de doublons par contenu)** : nouveau détecteur heuristique basé sur BLAKE3
  (`DuplicateDetectionConfig` dans `HeuristicThresholds`), **désactivé par défaut** — le hash exige de lire
  le fichier entier, contrairement aux échantillons bornés des autres détecteurs, donc opt-in explicite
  requis. Deux fichiers identiques par contenu mais de noms différents sont signalés `HighRisk` (jamais
  `Safe`). `xtask bench-scan` mesure le surcoût de la déduplication contre la baseline sans, documenté dans
  [docs/adr/0010-content-hash-duplicate-detection.md](docs/adr/0010-content-hash-duplicate-detection.md). ✅
- **Phase 12 (Mode agent CLI headless pour CI)** : `wg audit <path> --threshold-bytes <n> --format json`
  (`crates/wg-cli/src/commands/audit.rs`) — audite l'espace récupérable, jamais de suppression, code de
  sortie non-zéro distinct si le seuil est dépassé, testé de bout en bout sur le binaire compilé
  (`assert_cmd`, `crates/wg-cli/tests/audit_cli.rs`) sans dépendance TTY. ✅
- **Phase 13 (Synchronisation multi-machine du profil utilisateur)** : `wg profile export|import`
  (`SyncProfileUseCase`) — exporte favoris, exclusions, profils de scan et fichiers de règles utilisateur
  bruts (`RulesRepositoryPort::export_user_rule_files`/`import_user_rule_files`, additifs à défaut) dans un
  fichier `SyncedProfile` unique portant un hash d'intégrité BLAKE3 (détection de corruption, jamais une
  signature cryptographique, docs/adr/0011) et un numéro de version. Un export puis import sur une
  configuration vierge restaure exactement le même comportement de scan, vérifié par un test d'intégration
  bout en bout (`tests/integration/profile_sync_round_trip.rs`) ; un fichier corrompu ou d'une version
  future incompatible est rejeté avec un message clair, jamais partiellement appliqué. ✅
- **Phase 14 (Restauration guidée depuis l'historique)** : vérification technique préalable actée dans
  [docs/adr/0012-trash-locate-capability-by-os.md](docs/adr/0012-trash-locate-capability-by-os.md) — la
  localisation précise d'un élément dans la corbeille est fiable via `trash::os_limited` sur Windows/Linux,
  mais cette capacité **n'existe pas** sur macOS pour la crate `trash` utilisée. `TrashPort::locate_in_trash`
  (additif à défaut) retourne `ExactItem`/`TrashRootOnly`/`NotFound` ; sur macOS le repli ouvre toujours la
  racine de la corbeille avec un message explicite, jamais un échec silencieux. L'action "Localiser dans la
  corbeille" (`HistoryItemRow.tsx`) n'apparaît que pour les entrées `MovedToTrash`, jamais pour
  `DeletedPermanently`/`Failed`/`SkippedStateChanged` (test de rendu conditionnel Playwright). La couche
  Tauri (`history_commands.rs`), pas `wg-cli`, porte la dépendance à `tauri-plugin-opener`
  (`reveal_item_in_dir`/`open_path`). ✅ — avec un écart assumé : le comportement macOS (repli documenté)
  n'a pas pu être testé en direct dans cet environnement Windows, seulement vérifié par lecture du code.
- **Phase 15 (Tableau de bord multi-workspace)** : nouvel écran Workspaces (`nav.workspaces`, route
  `/workspaces`, additif — la navigation/le libellé existants ne changent pas), construit exclusivement
  depuis `HistoryRepositoryPort::list` (`WorkspaceDashboardUseCase`, aucun `FileSystemPort`/`TrashPort` en
  paramètre — l'absence de déclenchement de scan est garantie par construction, pas seulement à
  l'exécution). Par racine favorite : date du dernier scan, espace détecté/réclamé, tendance sur les N
  derniers scans (`WorkspaceTrendChart.tsx`, `recharts`) ; une racine sans historique affiche un état vide
  explicite, jamais un panic. Correction apportée en cours de route par rapport au texte initial de la
  roadmap : aucun `ScanSession` n'est en réalité jamais persisté (seul `CleanupHistoryEntry` l'est) — voir
  [docs/adr/0013-workspace-dashboard-data-source-and-navigation.md](docs/adr/0013-workspace-dashboard-data-source-and-navigation.md)
  pour la correction actée avant implémentation. ✅
- **Phase 16 (Espagnol)** : `apps/desktop/src/app/locales/es.json`, clé pour clé identique à `en.json`.
  `SupportedLocale` étendu à `"en" | "fr" | "es"`. Nouveau garde-fou automatisé
  (`apps/desktop/src/app/locales.test.ts`) comparant les clés — celui-ci protège désormais **aussi**
  `fr.json`, qui n'avait en réalité aucun test de parité avant cette phase malgré ce que la roadmap
  affirmait. Revue visuelle sans débordement horizontal sur nav/Réglages en espagnol confirmée par
  screenshots Playwright (`spanish-locale-layout.spec.ts`). ✅

Détail complet des jalons et ADR : voir [docs/09-roadmap-v2.md](docs/09-roadmap-v2.md) et les tags annotés
`v2.0.0`/`v2.0.1`.

- **Vérifié localement (Windows)** : `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace` (211 tests, 1 ignoré) sur les 12 crates Rust, `cargo run -p xtask --
  check-fs-boundary` ; côté frontend, `npx tsc --noEmit`, `npx eslint .` (0 erreur), `npx prettier --check .`,
  `npm run build`, `npx vitest run` (28 tests) et `npx playwright test` (8 parcours E2E) tous verts.
- **CI (`ci.yml`)** : matrice Windows/Linux/macOS pour `cargo test`, Windows/Linux pour la suite frontend.
  Le premier push de la v2.0.0 a révélé deux limites que cet environnement de développement (Windows
  uniquement, sans accès au runner GitHub réel) ne pouvait pas détecter localement : un test de
  localisation en corbeille supposant à tort un comportement uniforme entre OS (macOS ne peut pas
  distinguer un chemin jamais mis à la corbeille d'un chemin non vérifiable, corrigé en limitant le test
  à Windows/Linux) et une comparaison de chemin trop stricte sur le runner Windows hébergé (corrigée par
  une comparaison normalisée — parent canonisé, casse ignorée — avec repli en tentatives + diagnostic
  enrichi si le problème persiste). Voir les tags `v2.0.0`/`v2.0.1` pour le détail chronologique complet,
  disclosed plutôt que masqué.
- **Historique Git** : ce dépôt a été développé sans commits incrémentaux pendant la session
  d'implémentation des Phases 9-16, puis organisé rétroactivement phase par phase. Quelques fichiers de
  registre partagés entre phases (ex. `entities/mod.rs`, `ports/mod.rs`) ont été absorbés dans le tout
  premier commit sous leur forme cumulée finale — une poignée de commits intermédiaires ne compile donc pas
  isolément, seul l'état final de chaque tag est garanti vert. Documenté dans le message du tag `v2.0.0`.

## Structure du dépôt

Voir [docs/03-arborescence.md](docs/03-arborescence.md) pour le détail complet. Aperçu des 12 crates
(`crates/`) et de leur rôle :

| Crate | Couche | Rôle |
|---|---|---|
| `wg-domain` | Domaine | Entités, value objects, ports (traits), services purs — zéro dépendance I/O |
| `wg-application` | Application | Use Cases, orchestration via les ports |
| `wg-testkit` | Test | `InMemoryFileSystem`, fixtures synthétiques seedables |
| `wg-infra-rules` | Infrastructure | Chargeur YAML (Tier 1), fusion règles bundled/utilisateur |
| `wg-plugin-wasm` | Infrastructure | Runtime WASM sandboxé (Tier 2, v2.0) |
| `wg-infra-fs` | Infrastructure | `RealFileSystem`, `DryRunFileSystemDecorator` |
| `wg-infra-report` | Infrastructure | Export JSON/CSV/HTML (`askama`) |
| `wg-infra-history` | Infrastructure | Persistance JSON Lines de l'historique |
| `wg-infra-trash` | Infrastructure | Corbeille système par OS (crate `trash`) |
| `wg-infra-config` | Infrastructure | Configuration JSON (favoris, exclusions, profils, branding) |
| `wg-infra-checkpoint` | Infrastructure | Reprise après interruption |
| `wg-cli` | Présentation | Binaire headless : `scan`, `report`, `clean`, `audit`, `profile` |

Plus `apps/desktop` (présentation Tauri v2 + React), `xtask` (outillage : fixtures, benchmarks, validation),
`tests/` (tests d'intégration transverses), `rules/` (règles YAML Tier 1 + heuristiques), `perf/`
(baselines de performance versionnées), `examples/` (plugin WASM de démonstration).
