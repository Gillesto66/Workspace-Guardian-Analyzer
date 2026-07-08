# 06 — Feuille de route

Découpage en phases séquentielles, chacune avec un **jalon mesurable** (critère binaire, vérifiable, pas
une impression). Durées indicatives pour une petite équipe (1-3 devs) — à ajuster selon les ressources
réelles ; l'ordre des phases, lui, est une dépendance dure (chaque phase suppose la précédente terminée).

```mermaid
gantt
    dateFormat  YYYY-MM-DD
    title Workspace Guardian — Roadmap v1.0
    section Fondations
    Phase 0 - Fondations           :p0, 2026-07-13, 2w
    section Moteur
    Phase 1 - Scan MVP             :p1, after p0, 4w
    Phase 2 - Règles contextuelles :p2, after p1, 3w
    Phase 3 - Heuristiques         :p3, after p2, 2w
    Phase 4 - Pipeline & rapports  :p4, after p3, 3w
    section Produit
    Phase 5 - UI Tauri/React       :p5, after p4, 5w
    Phase 6 - Suppression sécurisée:p6, after p5, 2w
    section Qualité
    Phase 7 - Performance & robustesse :p7, after p6, 3w
    Phase 8 - Polish & release v1.0     :p8, after p7, 2w
```

Durée totale estimée : ~26 semaines (~6 mois) jusqu'à v1.0. Les dates de début sont indicatives (départ
hypothétique après validation de cette architecture).

---

## Phase 0 — Fondations (2 semaines)

**Contenu**
- Initialisation du workspace Cargo (`crates/wg-domain`, `wg-application` en squelette), `xtask`.
- **Squelette de l'abstraction du système de fichiers** : définition des traits `FileSystemPort` et
  `TrashPort` dans `wg-domain` (doc 04 §7), et création de la crate `wg-testkit` avec une première version
  d'`InMemoryFileSystem` — livrée dès cette phase car `wg-application` (Phase 1+) en dépend immédiatement
  pour ses tests unitaires, sans attendre l'adaptateur réel (`RealFileSystem`, Phase 1).
- **Squelette du moteur de règles en YAML** : structure `RuleSet`/`EcosystemRule` dans `wg-domain`, schéma
  `rules/schema/ecosystem-rule.schema.json`, et un `YamlRulesRepository` minimal dans `wg-infra-rules`
  capable de charger un unique fichier YAML de test (le jeu complet des 11 écosystèmes arrive en Phase 2).
- **Générateur de fixtures de performance** : `wg-testkit::synthetic_tree` + `xtask generate-fixtures`,
  avec trois presets nommés dès le départ — `small` (10 000 entrées), `medium` (100 000 entrées), `large`
  (1 000 000 d'entrées) — voir doc 07 §4. Poser ces presets dès la Phase 0 permet à chaque phase suivante
  de mesurer son impact sur la performance au fur et à mesure, plutôt que de découvrir un problème
  d'échelle tardivement en Phase 7.
- CI GitHub Actions : `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, matrice
  Windows/Linux/macOS, **`xtask check-fs-boundary`** (fitness function interdisant `std::fs`/`tokio::fs`
  hors des crates d'infrastructure — doc 02 §4.6) intégré dès ce stade pour qu'aucun code ultérieur ne
  puisse enfreindre la règle sans le remarquer immédiatement.
- `deny.toml` (licences/avisories), `rust-toolchain.toml`.
- Rédaction des premiers ADR (0001 à 0006, voir doc 03 — inclut désormais le choix YAML, l'abstraction FS
  et la stratégie de benchmarks non-régressifs).
- Mise en place du dépôt (README, CONTRIBUTING, LICENSE, SECURITY.md, gabarits d'issues/PR).

**Jalon mesurable**
- `cargo test --workspace` passe sur les 3 OS en CI.
- Les traits de ports (`FileSystemPort`, `RulesRepositoryPort`, etc.) compilent dans `wg-domain` avec zéro
  dépendance à `tokio`/`rayon`/`ignore` (vérifié par `cargo tree` filtré sur ce crate).
- `xtask check-fs-boundary` échoue volontairement sur un import `std::fs` injecté de test dans
  `wg-domain`, puis passe une fois retiré — preuve que la fitness function détecte réellement une
  violation avant même qu'il n'y ait de logique métier à protéger.
- `xtask generate-fixtures --preset small|medium|large` produit les trois arborescences synthétiques
  attendues (validation du nombre d'entrées généré, pas encore de mesure de performance à ce stade).
- Un fichier YAML de règle minimal (1 écosystème factice) est chargé avec succès par `YamlRulesRepository`
  et validé contre le schéma JSON.

## Phase 1 — Moteur de scan MVP (4 semaines)

**Contenu**
- Implémentation `wg-infra-fs` : `RealFileSystem` (via `ignore::WalkParallel` + Rayon), gestion des liens
  symboliques (non suivis par défaut), gestion des permissions refusées, `CancellationToken`, calcul de
  taille post-pruning.
- **`DryRunFileSystemDecorator`** implémenté en parallèle de `RealFileSystem` dès cette phase (pas repoussé
  à la Phase 6) : le mode dry-run doit être disponible dès que le moteur de scan fonctionne, puisqu'il
  s'agit du même mécanisme d'abstraction, pas d'une fonctionnalité additionnelle tardive.
- **Test de parité** (`filesystem_abstraction_parity.rs`) : la même suite de tests d'intégration du moteur
  de scan est exécutée une fois contre `RealFileSystem` (sur disque temporaire réel) et une fois contre
  `InMemoryFileSystem` (`wg-testkit`) — preuve concrète de la substituabilité de Liskov entre adaptateurs,
  pas seulement une affirmation dans la documentation.
- `wg-cli scan <path>` : sortie JSON brute des statistiques + candidats détectés (sans règles
  contextuelles encore — juste tailles et arbre agrégé), pour valider le moteur indépendamment de l'UI.
- Détection de montage réseau / disque rotatif (réduction automatique du parallélisme).
- **Premier run de `xtask bench-scan`** sur les presets `small`/`medium`/`large` (doc 06 Phase 0), résultats
  enregistrés comme baseline initiale dans `perf/baselines/*.json` (un baseline par OS de CI) — c'est le
  point de départ de la détection de régression pour toutes les phases suivantes.

**Jalon mesurable**
- Sur le preset `large` (1 000 000 d'entrées, généré par `xtask generate-fixtures`), le scan complet
  s'exécute en un temps borné et documenté ; ce temps devient le premier baseline non-régressif suivi par
  `bench.yml`.
- Mémoire résidente du processus de scan reste sous un budget fixé (ex. < 300 Mo) indépendamment du
  nombre de fichiers scannés (vérifié sur les presets `small`, `medium`, `large` — courbe plate, pas
  linéaire).
- Annulation d'un scan en cours produit l'événement `Cancelled` en moins de 200 ms (mesuré par test
  d'intégration `cancellation_and_resume.rs`), et ce comportement est identique (même test, même seuil)
  qu'il tourne contre `RealFileSystem` ou `InMemoryFileSystem`.
- `dry_run_never_writes.rs` prouve, en instrumentant `RealFileSystem` pour paniquer sur tout appel
  d'écriture, qu'un cycle scan → classification → "suppression" en mode dry-run ne déclenche **aucun**
  appel réel — le test échouerait si le décorateur oubliait d'intercepter un chemin de code.

## Phase 2 — Moteur de règles contextuelles (3 semaines)

**Contenu**
- `wg-domain::services::rules_engine` (matching, garde-fous `HARD_DENYLIST`, résolution de conflits).
- `wg-infra-rules` (chargement **YAML** bundled + utilisateur + fusion + rechargement à chaud, via
  `serde_yaml` — voir doc 05 §2 pour la justification du format et doc 08 pour le risque de maintenance
  assumé sur cette dépendance).
- Jeu de règles complet pour les 11 écosystèmes listés en doc 05 §8 (fichiers `rules/ecosystems/*.yaml`
  déjà rédigés en annexe de cette conception, à valider/enrichir durant la phase).
- Fixtures de test dédiées par écosystème (`tests/fixtures/<ecosystem>/`).
- Guide `docs/guides/authoring-ecosystem-rules.md` (rédigé en YAML).

**Jalon mesurable**
- 100 % des fixtures d'écosystème produisent exactement les candidats attendus (test de non-régression
  golden-file par écosystème).
- Un contributeur (test "à blanc" réalisé par un membre de l'équipe n'ayant pas écrit le moteur) ajoute un
  12e écosystème factice en suivant uniquement le guide, sans modifier `crates/wg-domain` ni
  `crates/wg-infra-rules`, en moins d'une heure.
- Test de non-régression `denylist_cannot_be_overridden` : une règle utilisateur qui tente de cibler
  `.git` est silencieusement rejetée avec avertissement, jamais appliquée.

## Phase 3 — Détection heuristique (2 semaines)

**Contenu**
- Détecteurs : archives, vidéos, logs anciens, bases SQLite, dumps SQL, images ISO, gros binaires.
- Seuils configurables (`HeuristicThresholds`), sniffing de magic bytes.

**Jalon mesurable**
- Sur un jeu de fixtures labellisées (mélange de vrais positifs et de pièges — ex. fichier `.iso`
  renommé `.txt`, fichier `.log` qui est en réalité une base SQLite), précision et rappel ≥ 95 % par
  détecteur.
- Modifier un seuil (ex. `large_binary_min_size`) via configuration change le résultat sans recompilation
  (test d'intégration dédié).

## Phase 4 — Pipeline complet & rapports (3 semaines)

**Contenu**
- `wg-application` : Use Cases complets (Scan → Analyse → Agrégation → Classification → Rapport).
- `wg-infra-report` : export JSON, CSV, rapport HTML autonome (template `askama`).
- `wg-infra-history` : persistance JSONL, comparaison avant/après.
- Mode dry-run de bout en bout (aucune écriture disque, mêmes rapports produits).

**Jalon mesurable**
- Les 3 formats d'export sont validés par comparaison à des fichiers de référence ("golden files") sur un
  jeu de candidats fixe.
- Un cycle complet dry-run (scan → rapport) ne produit **aucun appel syscall d'écriture/suppression**
  (vérifié par un test d'intégration instrumentant le port trash/fichier en mode espion —
  `TrashPort`/écriture bloqués en erreur volontaire pour prouver qu'ils ne sont jamais appelés en dry-run).

## Phase 5 — Interface Tauri v2 + React (5 semaines)

**Contenu**
- Écrans : lancement de scan, progression en direct, arbre de résultats virtualisé, filtres/recherche/tri,
  favoris, exclusions permanentes, écran de validation, historique, rapports, réglages.
- Pont d'événements Tauri avec coalescing (voir doc 02 §6).
- Composants `shadcn/ui` + Tailwind, thème clair/sombre.

**Jalon mesurable**
- Scénario manuel de bout en bout exécuté et documenté (scan d'un vrai poste de développeur avec plusieurs
  centaines de projets réels) sans blocage d'interface pendant le scan (frame rate UI non impacté grâce à
  la virtualisation et au coalescing d'événements).
- Tests Playwright couvrant le parcours critique (lancer un scan → voir des résultats → filtrer → simuler
  une suppression en dry-run) passent en CI pour au moins Windows et Linux.

## Phase 6 — Suppression sécurisée (2 semaines)

**Contenu**
- `wg-infra-trash` (intégration corbeille par OS via la crate `trash`).
- Re-vérification d'état juste avant suppression (détection de changement depuis le scan).
- Écran de confirmation avec revue individuelle obligatoire pour `Caution`/`Manual`.
- Journalisation complète (`tracing` + fichier de log rotatif).

**Jalon mesurable**
- Suite de tests couvrant : suppression réussie → entrée en corbeille vérifiable, candidat modifié entre
  scan et suppression → retiré automatiquement du lot avec notification, échec de permission → rapporté
  sans affecter les autres éléments du lot.
- Checklist de QA manuelle par OS (restauration effective depuis la corbeille système) exécutée et
  documentée pour Windows, macOS, Linux (GNOME/KDE, spécification XDG Trash).

## Phase 7 — Performance et robustesse (3 semaines)

**Contenu**
- Extension des presets de performance au-delà de `large` (1M) : ajout d'un preset `xlarge` (10 millions
  d'entrées via `InMemoryFileSystem`/`wg-testkit`) pour valider le passage à l'échelle > 2 To sans disque
  physique dédié, en complément d'une validation manuelle sur un jeu de données réel si disponible.
- **Suivi de régression consolidé** : `bench.yml` compare systématiquement chaque run aux baselines
  `perf/baselines/*.json` posés depuis la Phase 1, sur les 4 presets (`small`/`medium`/`large`/`xlarge`),
  et échoue la CI au-delà d'un seuil de régression (10 % par défaut, ajustable). Une mise à jour volontaire
  d'un baseline (après une optimisation ou un changement d'architecture assumé) passe par une PR dédiée et
  documentée, jamais silencieuse.
- Profilage mémoire (`dhat`/`heaptrack`/`valgrind massif` selon OS).
- Tests de charge sur systèmes de fichiers réseau simulés (partage SMB/NFS de test).
- Validation complète de la reprise après interruption sur de gros arbres.

**Jalon mesurable**
- La mémoire résidente reste bornée (indépendante du nombre total de fichiers) sur le preset `xlarge`
  (10 millions d'entrées, double de test `InMemoryFileSystem`), avec un plafond documenté et non-régressif
  en CI de performance (`bench.yml`).
- L'historique de `perf/baselines/*.json` couvre à ce stade au moins 6 exécutions significatives
  (une par phase depuis la Phase 1), permettant de visualiser l'évolution de la performance du moteur au
  fil du développement plutôt que de ne la découvrir qu'en fin de projet.
- Une interruption forcée (kill du process) suivie d'un redémarrage et d'une reprise ne recompte ni
  n'omet aucun sous-arbre déjà marqué complet (test déterministe avec injection de panne), y compris sur
  le preset `xlarge`.

## Phase 8 — Polish, documentation, packaging & release v1.0 (2 semaines)

**Contenu**
- Installeurs signés (MSI Windows, DMG macOS, AppImage/deb Linux) via `tauri-action`.
- Documentation utilisateur (site ou README enrichi), guide d'auteur de règles finalisé, i18n
  (au minimum FR/EN), accessibilité clavier de base sur les écrans critiques.
- Audit de sécurité léger (dépendances via `cargo-deny`/`npm audit`, revue du modèle de menace de la
  suppression).

**Jalon mesurable**
- Artefacts d'installation générés et testés (installation propre + désinstallation propre) sur les 3 OS.
- Aucune vulnérabilité connue de sévérité haute/critique dans les dépendances au moment de la release
  (rapport `cargo-deny`/`npm audit` propre ou exceptions documentées et justifiées).
- README + CONTRIBUTING + guide d'auteur de règles publiés et suivis effectivement par un testeur externe
  volontaire pour ajouter un écosystème sans assistance.

## Au-delà de v1.0 (backlog, non engageant)

- Tier 2 du moteur de règles : plugins WASM (`wg-plugin-wasm`) pour une détection avancée.
- Détection de doublons de fichiers par contenu (hash).
- Mode "agent" CLI headless pour intégration CI (audit d'espace disque de runners).
- Synchronisation d'un profil d'exclusions/règles entre plusieurs machines d'un même utilisateur.
