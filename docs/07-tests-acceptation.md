# 07 — Critères d'acceptation et stratégie de tests

## 1. Pyramide de tests

```mermaid
flowchart TB
    E2E["E2E (Playwright / Tauri WebDriver)\npeu nombreux, parcours critiques uniquement"]
    Perf["Tests de performance & charge\n(criterion + fixtures synthétiques massives)"]
    Integ["Tests d'intégration\n(wg-infra-* contre vrai système de fichiers temporaire)"]
    Unit["Tests unitaires\n(wg-domain, logique pure, sans I/O)"]

    Unit --> Integ --> Perf --> E2E
```

La majorité des cas (matching de règles, classification de risque, formatage, agrégation) doit être
couverte en tests **unitaires purs** dans `wg-domain`, car cette couche n'a aucune dépendance I/O — c'est
le niveau le moins cher à maintenir et le plus rapide à exécuter.

## 2. Tests unitaires (`wg-domain`)

**Couverture attendue** : ≥ 90 % de couverture de lignes sur `wg-domain` (mesuré via `cargo llvm-cov` en
CI), car cette crate ne contient que de la logique — l'absence d'I/O rend l'exhaustivité peu coûteuse.

| Zone | Exemples de cas testés |
|---|---|
| `rules_engine` | Matching simple (1 trigger → N cibles) ; cumul multi-écosystèmes sur le même dossier ; résolution de conflit "prudence maximale" ; `HARD_DENYLIST` non contournable même par règle utilisateur ; règle avec trigger absent → aucun match ; règle malformée ignorée sans panique |
| `classification` | Attribution correcte de `RiskLevel`/`Confidence` selon l'origine (`EcosystemRule` vs `Heuristic` vs `OrphanHeuristic`) |
| `heuristic_detectors::*` | Détection par extension, détection par magic bytes, faux extension (`.txt` renommé contenant un en-tête ISO), seuils configurables respectés aux bornes (`size == threshold - 1` vs `size == threshold`) |
| `aggregation` | Stats cumulées correctes sur une séquence d'événements synthétiques ; idempotence des checkpoints (rejouer un événement déjà agrégé ne double pas les totaux) |
| `value_objects` | `FileSize::human_readable` (bornes Ko/Mo/Go/To), `Confidence::new` clampe hors bornes |

Outils : tests natifs `#[test]`, `rstest` pour les cas paramétrés (ex. matrice extensions × seuils),
`proptest` pour les invariants (ex. « la somme des tailles d'un sous-arbre pruné égale la somme des tailles
de ses fichiers réels, quel que soit l'arbre synthétique généré, hors liens symboliques »).

## 3. Tests d'intégration (`tests/integration/`, crates `wg-infra-*`)

Exécutés contre de vrais répertoires temporaires (`tempfile`/`assert_fs`), sur les 3 OS via la matrice CI.

| Scénario | Ce qui est vérifié |
|---|---|
| `scan_nodejs_project.rs` (et un fichier par écosystème listé en doc 05 §8) | Le scan d'une fixture minimale reconnue produit exactement les candidats attendus (golden file) |
| `scan_monorepo_mixed.rs` | Un dossier avec `Cargo.toml` + `package.json` produit le cumul des deux jeux de cibles, sans conflit ni doublon |
| `symlink_cycle.rs` | Un lien symbolique pointant vers un ancêtre ne provoque ni boucle infinie ni crash ; le scan se termine dans un temps borné |
| `permission_denied.rs` | Un sous-dossier sans droit de lecture (`chmod 000` sur Unix / ACL restrictive sur Windows via `icacls`, tests `#[cfg]` adaptés par OS) est signalé en `ScanWarning::PermissionDenied` sans interrompre le reste du scan |
| `cancellation_and_resume.rs` | Annulation en cours de scan produit l'événement `Cancelled` sous 200 ms (mesuré) ; reprise ultérieure ne retraite pas les sous-arbres déjà marqués complets (compteurs identiques à un scan direct sans interruption) |
| `network_filesystem_detection.rs` | Sur un partage simulé (ex. conteneur Samba en CI Linux, ou point de montage loopback marqué comme réseau via double de test), le parallélisme est automatiquement réduit et un avertissement est émis |
| `trash_integration.rs` | Suppression réelle vers la corbeille système, puis vérification de présence dans la corbeille via l'API native de l'OS (pas seulement absence du chemin d'origine) |
| `state_changed_before_delete.rs` | Un fichier modifié entre le scan et la validation est automatiquement retiré du lot de suppression avec notification, jamais supprimé sur la base d'une info périmée |

## 4. Tests de performance automatisés

Objectif : prouver les contraintes non-fonctionnelles du doc 00 (> 2 To, millions de fichiers, mémoire
bornée) **sans nécessiter un disque physique de 2 To en CI**, et détecter toute régression de performance
**à chaque évolution du code**, pas seulement en fin de projet.

### 4.1 Presets de workspaces synthétiques

Quatre tailles nommées, définies une fois dans `wg-testkit::fixture_presets` et réutilisées partout
(tests d'intégration, benchmarks, CI) — voir doc 03 (crate `wg-testkit`) :

| Preset | Nombre d'entrées | Généré par défaut via | Usage principal |
|---|---|---|---|
| `small` | 10 000 | `InMemoryFileSystem` **et** fixture réelle sur disque | Tests d'intégration rapides, boucle de développement locale |
| `medium` | 100 000 | `InMemoryFileSystem` **et** fixture réelle sur disque (CI) | Benchmarks de référence à chaque PR |
| `large` | 1 000 000 | `InMemoryFileSystem` (par défaut) ; fixture réelle en option (nightly/local) | Validation de la mémoire bornée et du débit de scan |
| `xlarge` | 10 000 000 | `InMemoryFileSystem` uniquement | Simulation de l'échelle "> 2 To" sans disque physique dédié (Phase 7) |

Chaque preset génère un arbre **réaliste**, pas un simple tas de fichiers plats : mélange de profondeurs
de répertoires, présence de trigger files d'écosystèmes réels à des proportions configurables (pour que
les benchmarks mesurent aussi le coût du matching de règles, pas seulement le parcours brut), et une
fraction de liens symboliques/permissions refusées pour ne pas biaiser les mesures vers le seul cas
nominal.

### 4.2 Double de test (`FileSystemPort` synthétique) vs fixtures réelles

- **`InMemoryFileSystem`** (`wg-testkit`) : simule les presets ci-dessus en mémoire, avec une latence
  artificielle configurable par appel, permettant de valider la concurrence et les bornes mémoire du moteur
  (`wg-application`/`wg-domain`) indépendamment du disque réel — c'est le mode d'exécution par défaut en
  CI pour `medium`/`large`/`xlarge` (rapide, déterministe, ne dépend pas de la vitesse du disque du
  runner).
- **Fixtures réelles générées** (`xtask generate-fixtures --preset <small|medium|large> --on-disk`), pour
  une validation croisée périodique contre `RealFileSystem` — confirme que les mesures en mémoire restent
  représentatives d'un vrai système de fichiers (voir `filesystem_abstraction_parity.rs`, doc 03/06 Phase 1).

### 4.3 Benchmarks et suivi non-régressif

- **`criterion`** sur les points chauds identifiés : matching de règles par dossier, calcul de taille
  post-pruning, sérialisation des rapports.
- **`xtask bench-scan --preset <nom>`** exécute le scan complet sur un preset donné et produit un résultat
  chiffré (durée totale, débit entrées/s, pic mémoire résident) comparé au baseline correspondant dans
  `perf/baselines/<os>.json`.
- **`bench.yml`** (déclenché à chaque PR touchant `wg-domain`/`wg-application`/`wg-infra-fs`, plus
  nightly complet sur `xlarge`) : échoue si une régression dépasse le seuil configuré (10 % par défaut).
  Les baselines sont mis à jour uniquement via une PR explicite (jamais automatiquement), pour qu'une
  dégradation assumée (ex. contrepartie d'une fonctionnalité de sécurité supplémentaire) reste une décision
  tracée plutôt qu'un glissement silencieux.
- **Validation manuelle à grande échelle réelle** (> 2 To, plusieurs millions de fichiers réels) documentée
  comme procédure de QA avant chaque release majeure, sur un poste de test dédié — non automatisable en CI
  publique standard mais indispensable avant un tag v1.0, et utilisée pour calibrer la représentativité du
  preset `xlarge`.

**Critères d'acceptation chiffrés (à valider/ajuster en Phase 1, servent de cible initiale)**

| Métrique | Cible |
|---|---|
| Mémoire résidente pour un scan, quel que soit le nombre total de fichiers | < 300 Mo (hors coût fixe du runtime Tauri/webview) |
| Latence perçue d'annulation | < 200 ms |
| Débit de scan sur SSD, fichiers de taille moyenne | > 50 000 entrées/s par cœur alloué (ordre de grandeur, à calibrer en Phase 1) |
| Fluidité UI pendant un scan de plusieurs millions de fichiers | Aucune image perdue perceptible (pas de gel > 100 ms) grâce à la virtualisation et au coalescing d'événements |

## 5. Tests End-to-End (UI)

- Outillage : Playwright piloté via le support WebDriver de Tauri (ou fallback : tests fonctionnels sur le
  frontend seul avec un backend Tauri mocké via `@tauri-apps/api` en mode test, si l'intégration
  WebDriver s'avère instable multiplateforme — décision à trancher en Phase 5, documentée en ADR).
- Parcours critiques couverts :
  1. Lancer un scan sur un dossier de test → voir la progression → voir les candidats classés.
  2. Filtrer/rechercher/trier les résultats → ajouter un favori → ajouter une exclusion permanente.
  3. Sélectionner des candidats `Safe` et `ReviewRecommended` → écran de validation → refus d'une
     validation groupée tant que la revue individuelle des `ReviewRecommended` n'est pas faite.
  4. Exécuter en mode dry-run → vérifier qu'aucun fichier n'a été touché → consulter le rapport généré.
  5. Exécuter une suppression réelle sur un candidat de test → vérifier son apparition dans l'historique et
     la comparaison avant/après.

## 6. Critères d'acceptation globaux (Definition of Done v1.0)

Un critère est jugé atteint seulement s'il est vérifié par un test automatisé ou une procédure de QA
documentée et exécutée — pas par une simple relecture de code.

- [ ] Aucune suppression, réelle ou simulée, n'a jamais lieu sans passage explicite par l'écran de
      validation (garanti par construction : `ExecuteCleanupUseCase` exige un `UserConfirmation` signé par
      l'UI, absent en dry-run par design).
- [ ] `.git`/`.hg`/`.svn`/`.jj`/`.ssh`/`.gnupg` ne peuvent jamais apparaître comme candidats, quelle que
      soit la configuration de règles chargée (test de non-régression permanent).
- [ ] Les 11 écosystèmes du doc 05 §8 sont détectés à 100 % sur leurs fixtures de référence.
- [ ] Ajout d'un nouvel écosystème sans modification du code du cœur, validé par un testeur externe au
      moteur (Phase 2, jalon détaillé en doc 06).
- [ ] Mémoire bornée indépendamment du volume scanné (Phase 7).
- [ ] Annulation perçue sous 200 ms (Phase 1/7).
- [ ] Reprise après interruption sans double comptage ni omission (Phase 1/7).
- [ ] Suppression réversible via corbeille système vérifiée sur les 3 OS (Phase 6).
- [ ] Exports JSON/CSV/HTML valides et stables (golden files, Phase 4).
- [ ] CI verte (fmt, clippy, tests unitaires + intégration) sur Windows/Linux/macOS à chaque PR.
- [ ] Aucune vulnérabilité haute/critique connue dans les dépendances au moment du tag v1.0.

## 7. Outils de qualité continue

- `cargo fmt --check` + `cargo clippy -- -D warnings` bloquants en CI.
- `cargo-deny` (licences incompatibles, avisories de sécurité, doublons de versions).
- `cargo llvm-cov` pour la couverture (seuil minimum sur `wg-domain`, informatif ailleurs).
- ESLint + Prettier + `tsc --noEmit` côté frontend, bloquants en CI.
- Revue de code obligatoire (au moins une approbation) avant fusion sur la branche principale, y compris
  pour les fichiers de règles YAML (une règle mal calibrée a un impact direct sur la sécurité des données
  utilisateur).
