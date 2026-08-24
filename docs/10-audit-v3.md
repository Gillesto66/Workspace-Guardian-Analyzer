# 10 — Audit préalable à la V3

Audit réalisé avant toute implémentation V3, conformément au protocole de mission (Étapes 1-2). Méthode :
lecture directe du code source (`crates/`, `apps/desktop/src/`), des docs (`/docs`, ADRs, maquettes), et de
la configuration CI — pas une simple relecture de la documentation seule, cohérente avec l'exigence déjà
posée par `docs/audit-v1.0.md`. Aucune commande `cargo`/`npm` lourde n'a été exécutée (contrainte d'espace
disque de l'environnement actuel) ; ce point est documenté explicitement en §3 et devra être vérifié par
l'utilisateur lors de l'exécution réelle du CI.

## 0. Constat préalable : le projet n'est pas au point de départ décrit par la mission V3

La mission V3 est rédigée comme si le projet sortait d'une V2 "de base" (i18n FR/EN, cleanup développeur
uniquement). **Ce n'est pas l'état réel du dépôt.** Le projet est en réalité à la version **2.0.1**, ayant
déjà livré l'intégralité de `docs/09-roadmap-v2.md` (Phases 9-16) :

- plugins WASM Tier 2 (`wg-plugin-wasm`, ADR 0009)
- personnalisation (profils de scan, thème étendu, raccourcis clavier, templates de rapport, notifications)
- détection de doublons par hash de contenu (ADR 0010)
- mode CLI headless pour CI (`wg-cli audit`)
- synchronisation multi-machine du profil utilisateur (ADR 0011)
- restauration guidée depuis l'historique ("Localiser dans la corbeille", ADR 0012)
- tableau de bord multi-workspace (`/workspaces`, ADR 0013)
- **une troisième langue déjà présente : l'espagnol** (`es`), avec un garde-fou de parité de clés
  (`apps/desktop/src/app/locales.test.ts`) déjà en place pour FR et ES contre EN.

Voir §12 "Contradictions à trancher" pour le détail de ce que cela change concrètement dans le périmètre
demandé par la mission V3.

## 1. Architecture actuelle réelle

Ports & adapters strict, dépendance vérifiée mécaniquement (`xtask check-fs-boundary` + `cargo tree`).

| Crate | Rôle réel confirmé par lecture du code |
|---|---|
| `wg-domain` | Entités, value objects, ports (traits), services purs (`rules_engine`, `aggregation`, `heuristic_detectors`, `workspace_dashboard`). Zéro dépendance I/O. |
| `wg-application` | Use Cases : `scan_workspace`, `resume_scan`, `execute_cleanup`, `generate_report`, `load_history`, `manage_exclusions`, `manage_favorites`, `manage_plugins`, `manage_report_branding`, `manage_scan_profiles`, `sync_profile`, `workspace_dashboard`. |
| `wg-infra-fs` | `RealFileSystem`, `DryRunFileSystemDecorator`, `mount_detection`, `symlink_guard`, et **un module `platform/` déjà existant** : `platform/windows.rs`, `platform/linux.rs`, `platform/macos.rs`, `platform/fallback.rs`. |
| `wg-infra-rules` | Chargement YAML bundled + utilisateur, fusion. |
| `wg-infra-trash` | Adaptateur `trash` crate ; `TrashPort` complet (`move_to_trash`, `delete_permanently`, `locate_in_trash`, `is_available_for`). |
| `wg-infra-history` | JSONL append-only. |
| `wg-infra-report` | JSON/CSV/HTML (askama), branding additif. |
| `wg-infra-checkpoint` | Reprise après interruption, granularité "bucket" (sous-répertoire racine). |
| `wg-infra-config` | `AppConfig` (serde + `directories`). |
| `wg-plugin-wasm` | Sandbox `wasmtime`, port dédié `PluginDetectorPort`, jamais importé par `wg-domain`/`wg-application`. |
| `wg-cli` | Binaire headless, même Use Cases que le backend Tauri. |
| `wg-testkit` | `InMemoryFileSystem` (implémente `FileSystemPort` **et** `TrashPort`), générateur de fixtures. |

**Point clé pour la V3** : `wg-infra-fs/src/platform/{windows,linux,macos,fallback}.rs` est un précédent
architectural directement réutilisable pour la Section 9 de la mission ("adaptateurs spécifiques à l'OS").
Ne pas créer une nouvelle arborescence `platform/` redondante pour System Plus — soit étendre celle-ci si le
besoin est au niveau filesystem, soit répliquer strictement le même pattern dans un nouveau module dédié
(`wg-infra-system-residues/src/platform/` par ex.), jamais des `if cfg!(...)` dispersés (interdit explicite
de la mission §9 et de CLAUDE.md).

## 2. État des fonctionnalités V1 et V2

V1 (9 phases) et V2 (Phases 9-16) sont livrées et documentées (§0). Rien de spécifique à re-vérifier ici
au-delà de ce qui est détaillé dans les sections suivantes (règles, suppression, dashboard, i18n).

## 3. État des tests

Non ré-exécuté dans cet environnement (contrainte disque — cargo/npm non lancés). D'après lecture directe :

- `tests/integration/*.rs` : 13 fichiers couvrant scan/annulation/reprise, dry-run (deux angles : jamais
  d'écriture, et pipeline→rapport), doublons par hash, 11 écosystèmes en golden-files, parité
  `RealFileSystem`/`InMemoryFileSystem`, seuils heuristiques configurables, permission refusée, plugin Tier 2,
  synchronisation de profil, correspondance profil de scan ↔ options manuelles, cycle de symlink, agrégation
  du tableau de bord workspace.
- `crates/wg-infra-rules/tests` et `crates/wg-infra-report/tests` : tests dédiés par adaptateur (non
  détaillés ligne à ligne dans cet audit, présence confirmée).
- Frontend : `vitest` (dont `locales.test.ts`, garde-fou de parité de clés), `playwright` (E2E, Tauri API
  mockée par ADR 0007).
- CI (`.github/workflows/ci.yml`) : job Rust sur `windows-latest`/`ubuntu-latest`/`macos-latest` (fmt,
  clippy `-D warnings`, test, fitness functions) ; job frontend sur `windows-latest`/`ubuntu-latest`
  uniquement (lint, typecheck, build, vitest, playwright) — **pas de run frontend macOS**, cohérent avec le
  commit récent "fix(ci): ... macOS test scope". `bench.yml` séparé pour la non-régression perf.

**⚠️ Anomalie détectée, non liée à la V3, à traiter avant tout** : `git status` montre des fichiers
**supprimés localement mais toujours suivis par git** sous
`tests/fixtures/ecosystems/java_gradle/.gradle/**` (confirmé : `git ls-files` les liste, `git check-ignore`
ne les exclut pas). Ce dossier `.gradle/` fait partie de la fixture golden-file Gradle elle-même (le
répertoire `.gradle/` est vraisemblablement le fichier déclencheur/preuve testé par
`ecosystem_fixtures_golden.rs` pour l'écosystème `java_gradle`). Sa suppression locale casse potentiellement
ce test. Recommandation : `git checkout -- tests/fixtures/ecosystems/java_gradle/.gradle` pour restaurer
l'état commité **avant** de lancer `cargo test`, après confirmation que ce n'est pas une modification
volontaire en cours. Je n'ai pas exécuté cette restauration moi-même (action potentiellement destructive sur
un état que je ne peux pas garantir non-intentionnel).

**Résolu (voir §5 de la synthèse ci-dessous)** : suppression confirmée volontaire par l'utilisateur (poids
sur son poste) — la recommandation de restauration ci-dessus n'a **pas** été suivie. Le fixage retenu a été
inverse : `ecosystem_fixtures_golden.rs::scan_java_gradle_project` n'attend plus la cible `dot_gradle`
(aucune fixture `.gradle/` suivie par git), seule la cible `build` reste vérifiée.

## 4. État de l'internationalisation

Trois langues déjà présentes et complètes structurellement : `en.json` (référence), `fr.json`, `es.json`,
avec test de parité de clés bidirectionnel (clé manquante **et** clé orpheline). C'est la même complétude
que celle décrite comme objectif par la mission — **l'audit exhaustif écran-par-écran demandé n'est
cependant pas fait ici** (hors budget de cet audit ciblé), à l'exception d'une anomalie concrète trouvée par
sondage :

**⚠️ `WorkspacesPage.tsx` (écran `/workspaces`, Phase 15 V2) contient du texte anglais codé en dur, jamais
passé par `t()`** : titre "Workspaces", description "Recoverable space over time for your favorite roots,
from cleanup history alone — never triggers a scan.", état de chargement "Loading workspaces…", état vide
"No favorite roots yet — mark a root as a favorite from the Results screen to track it here." Ce sont des
candidats certains pour l'audit i18n de la V3 (Axe 2) — le garde-fou de parité de clés ne peut pas détecter
ce cas puisqu'aucune clé n'est utilisée du tout.

## 5. Architecture actuelle du moteur de règles

**Tier 1 (YAML déclaratif)** : `EcosystemRule { ecosystem: {id,name,version}, triggers: [{file}], targets:
[{id, pattern, kind, risk, category, description}] }` (`crates/wg-domain/src/rules/rule_set.rs`).

**Tier 2 (plugins WASM)** : `PluginDetectorPort`, sandbox `wasmtime`, `verified: false` par défaut (pas
d'infra de signature).

**`RiskLevel`** (`crates/wg-domain/src/value_objects/risk_level.rs`) : exactement 3 variantes —
`Safe`, `Caution`, `Manual` — avec résolution de conflit "le plus restrictif gagne" (`Ord`/`max`).
**Il n'existe pas de 4e niveau `Advanced`/`High Risk` séparé** : la mission V3 (§12) utilise 4 catégories
(Safe / Review Recommended / Advanced / High Risk). Voir §12 pour la décision à trancher.

**`HARD_DENYLIST`** (`crates/wg-domain/src/services/rules_engine.rs`) : `.git, .hg, .svn, .jj, .ssh,
.gnupg`, vérifié **deux fois** en défense en profondeur — au matching des règles ET juste avant la
suppression réelle dans `ExecuteCleanupUseCase::process_one`.

**Comparaison avec le modèle de `Rule` conceptuel demandé par la mission** (Identity / Scope / Detection
Conditions / Evidence / Classification / Risk Level / Confidence / Default Selection / User Explanation) :

| Champ demandé | Existe aujourd'hui ? | Sous quel nom |
|---|---|---|
| Identity | ✅ | `ecosystem.id` / `target.id` |
| Scope | ⚠️ partiel | implicite (répertoire scanné), pas de champ explicite |
| Detection Conditions | ✅ | `triggers[]` + `pattern` |
| Evidence | ⚠️ partiel | `CandidateOrigin` (variant + champs, ex. `trigger_file`) — pas un objet "Evidence" dédié et uniforme |
| Classification | ✅ | `category: CleanupCategory` |
| Risk Level | ✅ | `risk: RiskLevel` |
| Confidence | ⚠️ partiel | `Confidence(f32)` existe comme value object sur `CleanupCandidate`, mais **n'est pas un champ YAML authorable par règle** — calculée par le code selon le type d'origine, pas déclarée dans `rules/ecosystems/*.yaml` |
| Default Selection Policy | ❌ | n'existe pas comme champ ; dérivé implicitement côté UI de `risk == Safe` |
| User Explanation | ✅ | `description: String` |
| OS compatibility | ❌ | aucun champ ; les règles d'écosystème sont actuellement OS-agnostiques |

**Conclusion** : le moteur de règles Tier 1 actuel est un sous-ensemble du modèle visé par la V3. L'étendre
(ajouter `scope`, un objet `evidence` uniforme, `default_selection`, `os_compatibility`) est une évolution
**additive** du schéma (`rules/schema/ecosystem-rule.schema.json` + struct Rust), compatible avec le principe
"jamais de champ retiré" déjà suivi en V2 — pas une réécriture.

## 6. Architecture actuelle de suppression

`TrashPort` (`crates/wg-domain/src/ports/trash_port.rs`) expose déjà `move_to_trash`,
**`delete_permanently`**, `locate_in_trash`, `is_available_for`. La capacité technique de suppression
définitive **existe déjà** au niveau du port.

**Ce qui manque réellement** (`crates/wg-application/src/use_cases/execute_cleanup.rs`,
`process_one`) : le choix est **actuellement automatique et invisible pour l'utilisateur** — la corbeille est
utilisée si disponible, sinon `delete_permanently` est appelé silencieusement en repli, sans jamais demander
confirmation explicite à l'utilisateur pour ce cas précis. Il n'existe :

- aucun champ de préférence globale dans `AppConfig` (`MoveToTrash` / `AskEveryTime` / `PermanentDelete`) ;
- aucun champ de stratégie par nettoyage dans `CleanupRequest` (`crates/wg-application/src/use_cases/execute_cleanup.rs:32`) ;
- aucune UI de choix dans `CleanupConfirmationDialog.tsx` (seule option actuelle : case à cocher "dry run").

C'est un vrai travail neuf (Axe 4 de la mission), mais qui **s'appuie sur un port déjà complet** — pas de
nouvelle intégration OS nécessaire, seulement du câblage domaine/application/UI + une confirmation dédiée
explicite pour le mode permanent (déjà exigée à la fois par la mission V3 §6 et par l'esprit sécurité déjà
en place pour Caution/Manual).

## 7. Gestion actuelle du Dashboard

**Collision de nommage déjà identifiée et documentée par le projet lui-même (ADR 0013)**, pas une
découverte de cet audit mais un point que la mission V3 ignore et qu'il faut trancher avant de coder :

- La route `/` et le libellé de navigation `nav.dashboard` ("Dashboard") affichent en réalité **`ScanPage`**
  (l'écran de lancement de scan : dépôt/parcours de dossier, carte de racine récente, "Start Scan"). C'est
  ce qui correspond à la maquette `maquette/dashboard_overview/` (titre HTML "Workspace Guardian -
  Dashboard", contenu réel : "Drop a folder here or Browse", carte projet avec statut/taille/langages,
  "Estimated Recoverable Space", "Start Scan", stats "Projects Found / Potential Risks / Safe Targets").
- Un écran **distinct**, `/workspaces` (`WorkspacesPage.tsx`, Phase 15 V2), agrège l'historique de
  nettoyage par racine favorite — construit **exclusivement** depuis `HistoryRepositoryPort::list`
  (`WorkspaceDashboardUseCase` ne reçoit ni `FileSystemPort` ni `TrashPort` : par construction, il ne peut
  déclencher aucun scan). Alimenté par `useQuery` (React Query), pas de synchronisation "live" avec un ajout
  de dossier — il se rafraîchit seulement si la clé de requête est invalidée ou à la prochaine navigation.
- ADR 0013 qualifie déjà elle-même le libellé `nav.dashboard → ScanPage` de "trompeur", mais l'a laissé tel
  quel par prudence (ne pas casser des tests Playwright existants sans justification forte).

**Conséquence pour la mission V3 §3.2** ("quand l'utilisateur ajoute un dossier, le Dashboard doit se mettre
à jour immédiatement, les statistiques recalculées, les projets détectés actualisés") : cette exigence vise
très probablement **`ScanPage`** (le vrai "Dashboard" au sens de la maquette), **pas** `WorkspacesPage`
(qui n'a par construction aucune notion de "dossier ajouté récemment", seulement l'historique de nettoyage).
Voir §12 pour la décision à valider.

**État réel de la réactivité de `ScanPage` à l'ajout d'un dossier** : non vérifié en détail dans cet audit
(nécessite lecture complète de `ScanPage.tsx`, 181 lignes, reportée à la phase d'implémentation dédiée).

## 8. Dette technique pertinente pour la V3

- Aucun `unwrap()`/`expect()`/`panic!()` hors bloc `#[cfg(test)]` trouvé dans `wg-domain/src` et
  `wg-application/src` (recherche exhaustive par grep) — la règle CLAUDE.md est respectée mécaniquement à
  ce jour dans ces deux crates.
- `WorkspacesPage.tsx` : texte anglais en dur (§4).
- Anomalie de fixture Gradle non commitée (§3).
- Collision de nommage Dashboard/ScanPage déjà connue et non résolue (§7).
- `selectionStore.ts` (Zustand) n'expose que des primitives génériques (`toggle`, `setSelected(ids,
  selected)`, `clear`) — confirmé par lecture directe de `ResultsPage.tsx` et `ResultsTree.tsx` : **aucun
  bouton "Sélectionner tous les Safe" n'existe aujourd'hui**, dans le store ni dans l'UI. C'est un ajout net
  neuf mais trivial (le store expose déjà tout le nécessaire — `setSelected(safeIds, true)` — il ne manque
  que le calcul de `safeIds` et le bouton).

## 9. Risques liés à System Plus

Confirmé par recherche exhaustive (`registry`, `installed_app`, `uninstall`, `xdg`, `package_manager`,
`dpkg`, `rpm`, `residue` — aucune occurrence dans `crates/`) : **aucune détection de résidu d'application
n'existe aujourd'hui, ni scaffolding partiel.** C'est un mode entièrement neuf, avec un risque produit
identifié explicitement par la mission elle-même : une application listée comme "désinstallée" par une
source (registre Windows, `dpkg`) peut être un faux négatif/positif selon la méthode d'installation réelle
(portable, Store, Flatpak, etc.) — le principe "chercher des preuves avant classification" (mission §2.B)
doit être opérationnalisé avec au minimum deux sources croisées côté Windows (registre `Uninstall` +
présence de l'exécutable référencé) avant de qualifier une donnée de "résidu prouvé". Aucune dépendance
existante (`docs/08-dependances.md`) ne couvre cet accès (pas de crate `winreg` ni équivalent Linux
aujourd'hui) — dépendance neuve à justifier explicitement (interdiction CLAUDE.md des dépendances non
justifiées).

## 10. Risques liés au Custom Cleanup

Confirmé par recherche exhaustive (`extension`, `min_size`, `older_than`, `custom_rule`, `user_rule` — les
11 correspondances trouvées dans `wg-domain` sont toutes des faux positifs, occurrences du mot anglais
"extension" dans les détecteurs heuristiques existants ex. reconnaissance d'extension de fichier vidéo/log,
sans rapport avec un système de règles utilisateur combinables) : **aucun modèle de règle utilisateur
combinable (extension ET taille ET ancienneté ET emplacement) n'existe.** Risque principal identifié par la
mission elle-même (§10) : protection contre une règle utilisateur capable de cibler des chemins système
critiques — aucun mécanisme de ce type n'existe aujourd'hui à part le `HARD_DENYLIST` fixe (6 dossiers de
VCS/clés, pas une protection générale de type "racine système"/"dossier utilisateur sensible"). Cette
protection générale reste entièrement à concevoir, par OS (mission §10, dernier paragraphe).

## 11. Compatibilité Windows / Linux

- `wg-infra-fs/src/platform/{windows,linux,macos,fallback}.rs` déjà présent et suit exactement le pattern
  demandé par la mission §9 ("créer des adaptateurs spécifiques à l'OS... ne pas remplir le cœur métier de
  `if cfg!(...)` dispersés") — réutilisable comme référence de style pour System Plus.
- `ADR 0012` documente déjà une limitation cross-OS réelle et gérée proprement : `trash::os_limited`
  (localisation précise dans la corbeille) ne fonctionne que sur Windows/Linux, jamais sur macOS — fallback
  explicite `TrashRootOnly` avec message utilisateur, jamais un échec silencieux. Bon précédent à suivre pour
  toute nouvelle capacité OS-limitée en V3 (ex. détection de résidus System Plus, susceptible d'avoir une
  couverture différente par OS).
- CI : matrice Rust complète 3 OS ; **frontend testé seulement Windows/Linux** (macOS exclu du job
  frontend) — à garder à l'esprit si des tests Playwright V3 doivent couvrir spécifiquement une UX macOS.

## 12. Contradictions tranchées (validées par l'utilisateur le 2026-08-21)

1. **Langues** : FR/EN/ES confirmé comme périmètre définitif — pas de 4e langue en V3.
2. **"Le Dashboard"** : confirmé = `ScanPage` (route `/`), pas `WorkspacesPage` (`/workspaces`). C'est cet
   écran qui doit devenir réactif à l'ajout dynamique de dossiers (Phase 2).
3. **Niveaux de risque** : **`RiskLevel` est étendu à 4 variantes réelles** dans `wg-domain` (pas un simple
   mapping d'affichage). Impact confirmé : rupture de l'ordre `Ord`/`most_restrictive` actuel, tous les
   call-sites qui matchent sur `RiskLevel` (rules_engine, classification, execute_cleanup, frontend
   `lib/labels.ts`/`RiskBadge`) doivent être revus. Traité comme un ADR dédié en Phase 1 (voir
   `docs/11-roadmap-v3.md` Phase 1). Ordre proposé à confirmer à l'implémentation :
   `Safe < ReviewRecommended < Advanced < HighRisk` (reprend l'ordre littéral déjà utilisé par la mission
   V3 §12).
4. **Suppression définitive** : le comportement par défaut V1/V2 est **préservé** —
   `AppConfig.default_deletion_behavior` par défaut = `MoveToTrash`, avec repli automatique vers
   `PermanentDelete` uniquement si la corbeille est indisponible pour le chemin concerné (comportement
   inchangé). "Ask Every Time" et "Permanent Delete" deviennent des choix explicites disponibles, jamais le
   défaut.
5. **Fixture Gradle** (`tests/fixtures/ecosystems/java_gradle/.gradle/**`) : suppression confirmée
   volontaire par l'utilisateur — **ne pas restaurer**. `ecosystem_fixtures_golden.rs` pour `java_gradle`
   devra être revérifié à la prochaine exécution de `cargo test` (hors périmètre de cet audit, à surveiller
   en Phase 1). **Résolu** : le test golden ne dépend plus de la présence de `.gradle/` — seule la cible
   `build` est vérifiée pour cet écosystème (voir §3 ci-dessus).
