# Audit v1.0.0

Audit du dépôt à l'état du tag `v1.0.0`, réalisé localement (Windows) avant la première publication sur
GitHub. Méthode : chaque affirmation ci-dessous est adossée à une commande exécutée et son résultat réel
dans cet environnement, jamais à une relecture de code seule — cohérent avec l'exigence de
`docs/07-tests-acceptation.md §6` ("Un critère est jugé atteint seulement s'il est vérifié... pas par une
simple relecture de code").

## 1. Sécurité

### 1.1 Dépendances

```sh
cargo deny check   # advisories ok, bans ok, licenses ok, sources ok
npm audit           # found 0 vulnerabilities (apps/desktop, prod + dev)
```

Aucune vulnérabilité de sévérité haute/critique connue. Détail des corrections apportées pendant cet audit
(pas de suppression aveugle des alertes) :

- **`crossbeam-epoch`** : RUSTSEC-2026-0204 (déréférencement de pointeur invalide dans `fmt::Display`),
  corrigé par mise à jour réelle (`0.9.18` → `0.9.20`), pas par une exception.
- **`publish = false`** ajouté sur les 11 crates internes (elles ne sont pas destinées à crates.io) —
  corrige un faux positif `cargo-deny` (`wildcard`) tout en documentant correctement l'intention réelle du
  projet.
- **`MPL-2.0`** allow-listée : copyleft au niveau fichier uniquement (n'affecte jamais la licence
  MIT/Apache-2.0 de ce dépôt), tirée transitivement par la webview Tauri (`cssparser`, `selectors`,
  `dtoa-short`, `option-ext`).
- **16 avis "unmaintained" documentés comme exceptions acceptées** dans `deny.toml` (liaisons GTK3 sur
  Linux, `proc-macro-error`, famille `rust-unic`) : tous transitifs via Tauri v2 lui-même, aucun avec de
  correctif sûr disponible ("No safe upgrade is available" dans l'avis RustSec d'origine), à réévaluer à
  chaque montée de version majeure de `tauri`.

### 1.2 Modèle de menace de la suppression

Revue de `SECURITY.md`, `docs/01-risques-cas-limites.md §8`, `docs/02-architecture.md §9` : toujours exacts
après les changements de Phase 7 (le moteur de reprise ne touche que la lecture/traversée, jamais le
chemin de suppression). Garanties vérifiées par test, pas seulement documentées :

- `HARD_DENYLIST` (`.git`/`.hg`/`.svn`/`.jj`/`.ssh`/`.gnupg`) non contournable par une règle bundled ou
  utilisateur — `denylist_cannot_be_overridden`, `a_dot_git_directory_is_never_descended_into_nor_proposed`.
- Aucune suppression sans re-vérification d'état juste avant l'action —
  `a_candidate_whose_size_changed_since_the_scan_is_skipped_not_deleted`,
  `a_candidate_removed_since_the_scan_is_skipped_not_treated_as_a_failure`.
- Revue individuelle obligatoire pour tout candidat `Caution`/`Manual` —
  `a_caution_candidate_without_individual_review_is_refused`.
- Dry-run structurel (pas une branche conditionnelle) — `dry_run_never_writes.rs` instrumente
  `RealFileSystem` pour paniquer sur toute écriture réelle.

### 1.3 Périmètre non couvert par cet audit

- Pas de test d'intrusion externe ni de fuzzing du parseur YAML/JSON.
- Pas de revue par un tiers (l'audit est réalisé par le même agent qui a écrit le code — voir §6).

## 2. Qualité de code et conformité architecturale

```sh
cargo fmt --all -- --check          # clean
cargo clippy --workspace --all-targets -- -D warnings   # clean, 0 warning
cargo run -p xtask -- check-fs-boundary
# check-fs-boundary : OK — aucun accès I/O direct détecté dans crates/wg-domain, crates/wg-application.
```

La frontière Clean Architecture (`wg-domain`/`wg-application` sans I/O direct) est vérifiée mécaniquement à
chaque exécution, pas seulement par convention de revue. `cargo tree -p wg-domain` confirme l'absence de
`tokio`/`rayon`/`ignore` dans son arbre de dépendances.

Aucun `unwrap()`/`expect()`/`panic!()` hors tests (règle CLAUDE.md) — non vérifié mécaniquement (pas de
lint dédié configuré), vérifié par relecture au moment de l'écriture de chaque module ; un lint clippy
dédié (`clippy::unwrap_used`/`clippy::expect_used` en `deny` sur les crates non-test) serait un
renforcement legitime pour la V2, voir §7.

## 3. Tests

```sh
cargo test --workspace
# 150 tests, 0 échec, 1 ignoré (fault-injection xlarge, réservé au nightly CI)
```

Répartition par nature (pas seulement par nombre) :

| Catégorie | Exemples |
|---|---|
| Unitaires domaine | value objects, moteur de règles, détecteurs heuristiques, agrégation |
| Unitaires infrastructure | chaque adaptateur (`wg-infra-*`) testé isolément avec de vrais fichiers temporaires ou en mémoire |
| Intégration transverse | parité `RealFileSystem`/`InMemoryFileSystem`, annulation < 200 ms, dry-run n'écrit jamais, cycle de symlink, permission refusée, pipeline complet, 11 écosystèmes sur fixtures golden, reprise après panne |
| Frontend unitaire | `vitest` : 13 tests (formatters, labels, badge de risque) |
| Frontend E2E | `playwright` : parcours critique complet (scan → résultats → favori/exclusion → nettoyage simulé) |

**Non exécutable dans cet environnement** : matrice CI réelle sur Linux/macOS (jamais encore lancée, aucun
push effectué), restauration réelle depuis la corbeille sur macOS/Linux, test de reprise après panne à
l'échelle `xlarge` (10M entrées) — voir `perf/README.md` et le tag `v1.0.0` pour le détail exact de ce
dernier point.

## 4. Performance

```sh
cargo run -p xtask -- bench-scan --preset small,medium,large
```

Résultats déjà consignés dans `perf/baselines/windows-latest.json` (historique append-only). Le
`perf/README.md` documente explicitement le bruit de mesure observé sur cette machine de développement
partagée (variance de plusieurs centaines de pour cent sur des runs successifs du même preset) — ces
chiffres ne doivent pas être lus comme une référence absolue, seulement comme un point de départ honnête en
attendant le premier run réel sur runners GitHub dédiés.

## 5. Accessibilité et internationalisation

```sh
npx eslint .   # 0 erreur (dont eslint-plugin-jsx-a11y) — 12 avertissements pré-existants sans rapport avec l'a11y
```

FR/EN couvrent la totalité des écrans critiques (Scan, Scanner, Results, Cleanup, navigation, Settings) —
voir `apps/desktop/src/app/locales/{en,fr}.json`. Les libellés de risque/catégorie/origine
(`RiskBadge`, `lib/labels.ts`) restent en anglais non traduit : décision de périmètre assumée (traités
comme une terminologie technique stable plutôt que du texte UI), pas un oubli — à réévaluer en V2 si des
retours utilisateurs le demandent.

**Non vérifié dans cet environnement** : passage clavier complet à la souris (Tab/Maj+Tab/Entrée/Échap/
Flèches) sur un poste réel avec lecteur d'écran — `eslint-plugin-jsx-a11y` couvre les erreurs structurelles
mécaniquement détectables, pas l'expérience réelle au clavier/lecteur d'écran.

## 6. Limite méthodologique de cet audit

Cet audit a été réalisé par le même agent (Claude, assistant IA) qui a écrit l'implémentation auditée, dans
la même série de sessions. Ce n'est **pas un audit indépendant** au sens classique du terme : un même
agent peut reproduire ses propres angles morts. Sa valeur réelle est de documenter, avec des commandes
reproductibles et leurs résultats bruts, un état vérifiable — pas de se substituer à une revue humaine ou à
un audit de sécurité tiers avant tout usage en environnement sensible. `docs/07-tests-acceptation.md §7`
exige déjà une revue de code humaine (au moins une approbation) avant toute fusion sur `main` ; ce même
principe s'applique a fortiori à cet audit lui-même.

## 7. Recommandations pour la V2

Voir `docs/09-roadmap-v2.md` pour le détail complet. Éléments issus directement de cet audit :

1. Lints clippy dédiés (`unwrap_used`, `expect_used`, `panic`) en `deny` sur les crates non-test, pour
   vérifier mécaniquement une règle aujourd'hui seulement suivie par discipline d'écriture.
2. `cargo llvm-cov` intégré en CI avec un seuil minimum sur `wg-domain` (mentionné dans doc 07 §7, jamais
   exécuté faute d'installation locale dans cet environnement).
3. Premier run réel de `bench.yml`/`ci.yml` sur runners GitHub après le premier push, pour remplacer les
   baselines "poste de développement" par des mesures de référence stables.
4. Revue de sécurité par un tiers humain avant tout usage en contexte sensible (voir §6).
