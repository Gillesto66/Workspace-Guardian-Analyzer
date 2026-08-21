# 11 — Roadmap V3 (proposition, soumise à validation)

Fait suite à `docs/10-audit-v3.md`. Cette roadmap réutilise au maximum l'existant (moteur de règles Tier 1,
`TrashPort`, `platform/` par OS, `AppConfig` additif, stores Zustand + React Query) plutôt que de réécrire —
conformément à la règle absolue CLAUDE.md ("ne jamais casser une fonctionnalité existante") et au principe
déjà suivi en V2 ("compatibilité ascendante : nouveaux champs avec valeur par défaut, jamais de champ
retiré"). Comme docs/06 et docs/09, chaque phase porte un jalon mesurable, pas une intention.

**Décisions bloquantes tranchées le 2026-08-21** (voir `docs/10-audit-v3.md` §12 pour le détail) : FR/EN/ES
sans 4e langue ; "Dashboard" = `ScanPage` (route `/`) ; `RiskLevel` étendu à 4 variantes réelles (rupture
domaine assumée, ADR dédié en Phase 1) ; `MoveToTrash` reste le défaut de suppression ; fixture Gradle
supprimée volontairement, non restaurée. Cette roadmap intègre déjà ces décisions ci-dessous.

**Statut d'implémentation (2026-08-21)** : Phases 1 à 4 codées dans cette session (voir détail dans chaque
section). **Non exécuté dans cet environnement** — contrainte de stockage disque de l'utilisateur — :
`cargo fmt`/`cargo clippy`/`cargo test`/`cargo build`, `npm install`/`npm run build`/`npm test`/
`npm run test:e2e`. Toutes les modifications ont été relues manuellement (grep exhaustif de non-régression,
validation JSON/parité des dictionnaires via un script Node autonome sans dépendance) mais **restent à
valider par une exécution réelle de la suite avant merge**, conformément à docs/07-tests-acceptation.md §6
("un critère est jugé atteint seulement s'il est vérifié... pas par une simple relecture de code").

## Principes directeurs (hérités de v1/v2, inchangés)

1. Sécurité avant fonctionnalité — aucune option de personnalisation (Custom Cleanup, Full Delete) ne peut
   contourner le `HARD_DENYLIST` ni la revue individuelle obligatoire Caution/Manual.
2. Extensibilité par données avant code — un rule Custom Cleanup est un jeu de conditions déclaratives
   (extension/taille/âge/emplacement), jamais un point d'exécution de code arbitraire côté utilisateur.
3. Compatibilité ascendante stricte — tout nouveau champ (`AppConfig`, `RuleSet`, `CleanupCandidate`) est
   additif avec valeur par défaut ; aucun renommage/suppression de route, clé i18n ou champ existant sans
   ADR dédié.
4. Confiance > performance brute > nombre de fonctionnalités (mission V3, priorité absolue).

## Architecture V3 proposée (réutilisation de l'existant)

- **Risk model** : `RiskLevel` étendu à 4 variantes réelles (`Safe`, `ReviewRecommended`, `Advanced`,
  `HighRisk`), ordre `Safe < ReviewRecommended < Advanced < HighRisk` pour `most_restrictive`/`Ord`. Décision
  validée par l'utilisateur (docs/10 §12) — traiter comme un ADR dédié (`docs/adr/0014-...`) documentant la
  rupture et la migration de tous les call-sites (voir Phase 1).
- **Rule struct** : étendre `CleanupTarget`/`EcosystemRule` (`crates/wg-domain/src/rules/rule_set.rs`) avec
  des champs additifs optionnels (`#[serde(default)]`) : `default_selection: bool` (défaut dérivé de `risk ==
  Safe` si absent, jamais une rupture), `os_compatibility: Option<Vec<TargetOs>>`. Ne pas introduire
  `evidence`/`scope` comme champs YAML tant qu'aucun cas d'usage concret (System Plus, Custom Cleanup) n'en a
  besoin — les ajouter au moment de Phase 6/7 seulement, avec le cas d'usage réel qui les justifie.
- **Modes** (Developer / System Plus / Custom) : un nouveau value object `CleanupMode` dans `wg-domain`,
  porté par `CleanupCandidate.mode` (champ additif). Le Tier 1 existant devient nativement `Mode::Developer`.
  Pas de nouvelle crate `wg-domain` par mode — un mode est une facette de classification, pas une couche
  d'architecture séparée.
- **System Plus** : nouvelle crate d'infrastructure dédiée (ex. `wg-infra-system-residues`), avec son propre
  `platform/{windows,linux}.rs` répliquant exactement le pattern déjà utilisé dans `wg-infra-fs/src/platform/`
  — jamais de `cfg!()` dispersé dans `wg-domain`. Port dédié `SystemResidueDetectorPort` dans `wg-domain`
  (même famille que `PluginDetectorPort`), jamais réutiliser `RulesRepositoryPort` (sémantique différente :
  preuve d'absence d'application, pas un pattern de fichier).
- **Custom Cleanup** : nouvelle entité `CustomRule` dans `wg-domain` (extensions, taille min, âge min,
  emplacements, combinaison ET) + nouveau port `CustomRulesRepositoryPort` (persistance via
  `wg-infra-config`, réutilisant le pattern additif déjà utilisé pour `scan_profiles`). La protection contre
  les chemins système critiques réutilise/étend `HARD_DENYLIST` avec une seconde liste **non
  désactivable non plus**, mais distincte (le `HARD_DENYLIST` reste réservé aux VCS/clés ; une nouvelle
  liste `SYSTEM_CRITICAL_PATHS` par OS couvre les racines système).
- **Full Delete** : câblage pur (§ Phase 5), aucune nouvelle crate — `TrashPort` a déjà tout le nécessaire.
- **Selection globale Safe** : frontend pur (§ Phase 2), aucun changement backend.
- **Tutoriel** : frontend pur, nouveau `features/onboarding/`, persistance via `AppConfig` (nouveau champ
  additif `tutorial_completed: bool` ou équivalent côté `wg-infra-config`) plutôt qu'un état purement
  local-storage, pour rester cohérent avec le principe "un seul répertoire de configuration source de
  vérité" déjà en place.

## Phase 0 — Audit de l'existant ✅

Voir `docs/10-audit-v3.md`. Critère de sortie : rapport d'audit produit — **atteint**. Reste bloquant :
décisions ouvertes (§ ci-dessous) à valider par l'utilisateur avant Phase 1.

## Phase 1 — Fondations V3 ✅ (implémenté, non compilé/testé dans cet environnement)

**Contenu — recadré à l'implémentation** : `CleanupMode`, `CleanupTarget.default_selection`/
`os_compatibility` et les champs de suppression (`AppConfig.default_deletion_behavior`,
`CleanupRequest.deletion_strategy`) n'ont aucun appelant avant respectivement Phase 6/7 et Phase 5 — les
ajouter ici serait du code spéculatif sans utilisateur réel (interdit CLAUDE.md : "pas de dette technique
volontaire", "pas d'optimisation/abstraction prématurée"). Ils sont donc déplacés dans les phases qui en ont
réellement besoin (voir Phase 5/6/7 plus bas). Phase 1 se limite à la seule fondation dont Phase 2 dépend
réellement : l'extension de `RiskLevel`.

- **ADR 0014** documentant l'extension de `RiskLevel` (`Safe`/`ReviewRecommended`/`Advanced`/`HighRisk`),
  la nouvelle sémantique de `most_restrictive`, et le mapping de migration explicite depuis les 3 variantes
  actuelles :
  - `Caution` (v1/v2) → `ReviewRecommended` (toute règle d'écosystème/heuristique existante marquée
    `Caution` dans les YAML bundlés devient `ReviewRecommended`, comportement de sélection inchangé : jamais
    pré-sélectionné, revue individuelle obligatoire).
  - `Manual` (v1/v2) → `HighRisk` (idem, comportement inchangé).
  - `Advanced` est **nouveau**, réservé aux futures origines `PluginRule`/`CustomRule` (Phase 6/7) — jamais
    assigné par une règle d'écosystème Tier 1 bundlée aujourd'hui (aucun call-site actuel ne l'émet).
  - Représentation sérialisée : `#[serde(rename_all = "kebab-case")]` (au lieu de `lowercase`), pour rester
    cohérent avec la convention déjà utilisée par `CleanupCategory` dans ce même fichier — `safe`,
    `review-recommended`, `advanced`, `high-risk`.
  - **Aucune compatibilité ascendante JSONL à gérer** : vérifié par lecture de `CleanupHistoryItem`
    (`crates/wg-domain/src/ports/history_repository_port.rs`) et de `wg-infra-checkpoint` — `RiskLevel`
    n'est persisté nulle part sur disque aujourd'hui (seulement transitoire : IPC Tauri, sortie CLI,
    exports rapport JSON/CSV/HTML qui ne sont jamais relus par l'application). Pas d'alias serde nécessaire.
  - Tous les call-sites qui construisent/comparent `RiskLevel` sont recensés et mis à jour : les 7
    détecteurs heuristiques, `rules_engine.rs` (tests), `aggregation.rs` (test), `execute_cleanup.rs`
    (`candidate.risk != RiskLevel::Safe` reste correct tel quel — toute variante non-`Safe` continue
    d'exiger une revue individuelle, aucun changement de logique requis ici au-delà du renommage dans les
    tests), `wg-cli/commands/clean.rs` (drapeaux `--include-caution`/`--include-manual` renommés
    `--include-review-recommended`/`--include-advanced`/`--include-high-risk`), `wg-infra-report/labels.rs`
    + golden files (`report.json`/`.csv`/`.html`), `wg-testkit::in_memory_fs`, `wg-infra-fs::walk_parallel_fs`,
    `rules/schema/ecosystem-rule.schema.json`, les 11 `rules/ecosystems/*.yaml`, et côté frontend
    `lib/types.ts`/`lib/labels.ts`/`RiskBadge`/`FiltersBar`.
  - `CleanupMode`, `CleanupTarget.default_selection`/`os_compatibility`, `AppConfig.default_deletion_behavior`
    et `CleanupRequest.deletion_strategy` sont **volontairement reportés** à Phase 5/6/7 (voir note
    "recadré à l'implémentation" ci-dessus).

**Jalon mesurable**
- Recherche exhaustive (`grep -rn "RiskLevel::Caution\|RiskLevel::Manual"`) ne retourne plus aucune
  occurrence dans `crates/` après migration — preuve mécanique que le renommage est complet, pas partiel.
- Les 13 fichiers `tests/integration/*.rs` existants continuent de passer après migration (renommage
  mécanique des assertions `Caution`/`Manual`, jamais une réécriture de leur intention).
- Les 3 golden files (`report.json`/`.csv`/`.html`) reflètent les nouvelles valeurs kebab-case et les tests
  `golden_files.rs` associés passent.
- Un jeu de fixtures YAML existant (11 écosystèmes) charge sans erreur avec les nouvelles valeurs `risk:`.

## Phase 2 — Fluidité et Dashboard ✅ (implémenté, non compilé/testé dans cet environnement)

**Contenu**
- **Sélection globale Safe** : `selectionStore.ts` gagne `selectAllWithRisk(candidates, risk)` /
  `deselectAllWithRisk(...)` (au-dessus des primitives existantes `toggle`/`setSelected`/`clear`, sans les
  modifier) ; boutons dédiés dans `ResultsPage.tsx` ("Tout sélectionner", "Tout désélectionner",
  "Sélectionner les Safe", "Désélectionner les Safe").
- **Ajout dynamique de dossiers** : cible confirmée = `ScanPage.tsx` (route `/`, le vrai "Dashboard" au sens
  maquette) — lecture complète de son état actuel avant modification (protocole §22 mission). Objectif :
  l'ajout d'une racine met à jour la liste de projets/statistiques sans rechargement complet, via l'état
  React Query / Zustand déjà en place (pas de nouvelle lib de state management, cohérent avec la contrainte
  mission §3.2).

**Jalon mesurable**
- Test de composant : cliquer "Sélectionner les Safe" sur un jeu de candidats mixte ne sélectionne que ceux
  à `risk === "safe"`, jamais `caution`/`manual`.
- Test de composant : ajouter un second dossier met à jour les statistiques affichées sans navigation
  manuelle (assertion sur le DOM après l'action, pas seulement sur l'état du store).

## Phase 3 — Internationalisation complète ✅ (implémenté, non compilé/testé dans cet environnement)

**Contenu**
- Corriger `WorkspacesPage.tsx` (texte anglais en dur identifié en docs/10 §4) : nouvelles clés i18n dans
  les 3 dictionnaires existants (`en`/`fr`/`es`), aucune 4e langue ajoutée (décision ouverte #1).
- Audit exhaustif écran par écran (liste mission §4 : navigation, dashboard, boutons, titres, tableaux,
  filtres, réglages, tutoriel, confirmations, erreurs, notifications, états vides, chargements, messages de
  sécurité, modales, descriptions de règles, résultats de scan, catégories de nettoyage, historique, exports).
- Étendre `locales.test.ts` (garde-fou déjà existant) si un nouveau type de gap est trouvé (ex. un test qui
  grep le code source pour des chaînes JSX suspectes non wrappées par `t()`, en complément du test de parité
  de clés déjà en place qui ne couvre que les dictionnaires entre eux).

**Jalon mesurable**
- Zéro chaîne utilisateur visible non traduite sur les écrans audités (checklist manuelle documentée, écran
  par écran).
- `locales.test.ts` reste vert avec les nouvelles clés ajoutées dans les 3 dictionnaires.

## Phase 4 — Tutoriel ✅ (implémenté, non compilé/testé dans cet environnement)

**Contenu**
- Nouveau `features/onboarding/` : composants < 300 lignes (contrainte CLAUDE.md), respectant le Design
  System existant (`components/ui`).
- Séquence : Dashboard → ajout dossier → scan → niveaux de confiance → sélection Safe → sélection manuelle
  sensible → Corbeille vs définitif → 3 modes (Developer/System Plus/Custom) → confirmation → historique
  (mission §5, 10 étapes).
- Persistance de complétion additive dans `AppConfig` (voir Architecture V3 proposée ci-dessus).
- Accessible depuis Settings/Help pour rejouer, jamais bloquant.

**Dépendances** : Phase 6/7 doivent au moins exister conceptuellement pour que les étapes 8 (3 modes) aient
un sens réel — ou le tutoriel décrit ces modes en préparation, activés au fur et à mesure de leur
disponibilité (à trancher à l'implémentation selon l'avancement réel des Phases 6/7 à ce moment).

**Jalon mesurable**
- Premier lancement affiche le tutoriel ; un flag de complétion persisté empêche sa réapparition automatique
  au lancement suivant.
- "Rejouer le tutoriel" depuis Settings fonctionne à tout moment sans redémarrage de l'application.

## Phase 5 — Full Delete ✅ (implémenté, non compilé/testé dans cet environnement)

**Contenu**
- UI : `CleanupConfirmationDialog.tsx` gagne un choix explicite (pas un simple toggle ambigu — mission §6)
  quand `AppConfig.default_deletion_behavior == AskEveryTime`, avec confirmation dédiée pour le mode
  Permanent affichant nombre d'éléments, espace concerné, et mention explicite du caractère irréversible.
- Réglages : section "Comportement de suppression par défaut" (Move to Trash / Ask Every Time / Permanent
  Delete).
- Backend : `ExecuteCleanupUseCase::process_one` respecte `CleanupRequest.deletion_strategy` s'il est fourni,
  sinon retombe sur le comportement actuel (repli automatique trash→permanent) — confirmé comme le défaut
  V3 (`AppConfig.default_deletion_behavior == MoveToTrash`), comportement V1/V2 inchangé par défaut.

**Jalon mesurable**
- Suite de tests étendant `execute_cleanup.rs` existant (jamais remplacé) : `PermanentDelete` explicite
  supprime bien sans passer par la corbeille même quand celle-ci est disponible ; `MoveToTrash` explicite
  échoue proprement (jamais un repli silencieux vers permanent) si la corbeille n'est pas disponible pour ce
  chemin, avec un message clair à l'utilisateur.
- Test de confirmation UI : le mode Permanent ne peut jamais être déclenché sans un second geste de
  confirmation explicite distinct du bouton principal.

## Phase 6 — System Plus ✅ (MVP Windows uniquement, voir docs/adr/0015 — non compilé/testé)

**Contenu** — périmètre volontairement limité au démarrage (mission §6, avertissement explicite) :
- Windows d'abord : détection croisée (clé de registre `Uninstall` + vérification de l'existence réelle de
  l'exécutable référencé) avant toute classification "résiduel". Une seule catégorie de preuve pour
  commencer (ex. dossier `AppData\Local` dont l'éditeur/nom correspond exactement à une entrée de
  désinstallation absente), pas une couverture large immédiate.
- Chaque nouvelle catégorie de résidu = une règle + justification + tests + doc, ajoutée une par une
  (mission §6, dernier paragraphe).
- Linux dans un second temps : XDG (`~/.cache`, `~/.config`) croisé avec `dpkg`/gestionnaire de paquets
  détecté à l'exécution — jamais supposer la disponibilité d'une seule source.
- Aucun élément High Risk pré-sélectionné, aucune promesse de nettoyage "sans risque" (interdiction
  mission §21).

**Jalon mesurable**
- Sur un jeu de fixtures simulant une application désinstallée avec preuve croisée positive, le résidu est
  détecté avec la preuve exacte affichée (application associée, preuve d'absence, taille, dernière
  modification, règle déclenchante, confiance, risque).
- Sur un jeu de fixtures simulant une application **installée** (clé de registre présente), aucun résidu
  n'est proposé même si le nom du dossier ressemble à un résidu (test de non-faux-positif dédié).

## Phase 7 — Custom Cleanup ✅ (MVP fichiers uniquement, voir docs/adr/0016 — non compilé/testé)

**Contenu**
- `CustomRule` (extensions, taille min, âge min, emplacements, combinaison ET), preview obligatoire avant
  exécution, dry-run obligatoire à la première exécution d'une règle neuve, exclusions de chemins,
  avertissement sur emplacement sensible, protection `SYSTEM_CRITICAL_PATHS` (Architecture V3 ci-dessus).
- Classification systématique `User Defined`, jamais `Safe` par défaut (une règle utilisateur n'a jamais la
  preuve contextuelle d'une règle d'écosystème bundled).

**Jalon mesurable**
- Une règle combinée (extension `.log` ET taille > 100 Mo ET non modifié depuis 90 jours) produit exactement
  l'ensemble de fichiers attendu sur fixture, prévisualisable avant toute exécution.
- Une règle qui matcherait un `SYSTEM_CRITICAL_PATHS` est bloquée avec avertissement explicite, jamais
  silencieusement acceptée.

## Phase 8 — Hardening ⚠️ (revue de code faite, mesures réelles non faites dans cet environnement)

**Ce qui a été fait dans cette session** (revue statique, sans exécution) :
- Recherche exhaustive de `unwrap()`/`expect()`/`panic!()` hors `#[cfg(test)]` sur tout le code Phase 5-7 —
  aucune occurrence en dehors des modules de test.
- Correction d'une violation architecturale trouvée pendant cette revue : `is_system_critical_path` lisait
  `std::env` directement dans `wg-domain` (Custom Cleanup) — corrigé pour rester une fonction pure recevant
  le dossier utilisateur en paramètre (voir docs/adr/0016).
- Recherche exhaustive de non-régression sur le renommage `RiskLevel` (Phase 1) après tout le code ajouté
  en Phase 5-7 — aucune occurrence résiduelle de `RiskLevel::Caution`/`RiskLevel::Manual`.
- Parité stricte des 3 dictionnaires de traduction revalidée après chaque phase (254 clés × 3, script Node
  autonome sans dépendance).
- Confirmation qu'aucun fichier de `wg-infra-fs`/`walk_parallel_fs.rs` (chemin de scan Developer déjà
  éprouvé) n'a été modifié par les Phases 6/7 — zéro risque de régression sur ce chemin par construction,
  pas seulement par test (docs/adr/0016).

**Ce qui n'a explicitement pas été fait** (contrainte de stockage disque de l'environnement d'exécution,
cargo/npm jamais installés/exécutés ici — voir note en tête de document) :
- `xtask bench-scan` réel sur les presets, comparaison aux baselines `perf/baselines/*.json`.
- Exécution effective de `cargo test --workspace`, `cargo clippy`, `cargo fmt --check`.
- Tests Windows réels du code `wg-infra-system-residues` (registre, `winreg`) — écrit et relu avec soin
  mais jamais compilé faute de toolchain `x86_64-pc-windows-msvc` dans cet environnement.
- Tests Linux/macOS réels de la suite Playwright/vitest.

**Jalon mesurable — reporté** : "aucune régression > 10 % sur les presets existants avec les nouveaux
modes activés" ne peut être vérifié qu'en exécutant réellement `bench.yml`/`xtask bench-scan`, à faire
avant toute release (voir Phase 9).

## Phase 9 — Release Candidate

**Contenu** : packaging, changelog, mise à jour de toute la documentation listée mission §19 (dont
`docs/10-audit-v3.md`/`docs/11-roadmap-v3.md` eux-mêmes restent la référence historique, pas à réécrire).

**Jalon mesurable** : identique au gabarit déjà utilisé Phase 8 de docs/06-roadmap.md (installeurs testés,
`cargo-deny`/`npm audit` propres, doc suivie par un testeur externe).

## Phase 10 — Release V3

Identique au gabarit mission §18 Phase 10.

## Décisions validées (2026-08-21)

Voir `docs/10-audit-v3.md` §12 pour le détail complet. Toutes les décisions bloquantes identifiées à l'issue
de l'audit ont été tranchées par l'utilisateur ; Phase 1 peut démarrer sur cette base.
