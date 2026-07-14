# Contribuer à Workspace Guardian

Merci de vouloir contribuer. Ce document résume les règles pratiques ; les règles de fond (architecture,
sécurité, exigences non-fonctionnelles) sont dans [`docs/`](docs/) et sont la seule référence fonctionnelle.

## Prérequis

- Rust stable (voir `rust-toolchain.toml`, installé automatiquement par `rustup` si vous ouvrez le dépôt).
- `cargo-deny` (`cargo install cargo-deny`) pour l'audit de licences/vulnérabilités en local.
- `cargo-llvm-cov` (optionnel, pour la couverture de `wg-domain`).

## Boucle de développement — moteur (Rust)

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p xtask -- check-fs-boundary
```

Ces quatre commandes sont exactement celles exécutées par la CI (`.github/workflows/ci.yml`) : un
échec local est un échec en CI, sans surprise.

## Boucle de développement — application desktop (`apps/desktop`)

```sh
npm run lint
npx prettier --check .
npx tsc --noEmit
npx vitest run
npm run build
npx playwright test
```

`npm run lint` inclut `eslint-plugin-jsx-a11y` (Phase 8) : un contrôle interactif mal formé (label non
associé, gestionnaire de clic sans équivalent clavier) est une erreur de lint, pas une découverte tardive en
revue manuelle. Toute nouvelle chaîne visible par l'utilisateur sur un écran critique (Scan, Résultats,
confirmation de nettoyage, navigation) doit passer par `useTranslation()`/`t("...")` et exister dans
`src/app/locales/{en,fr}.json` — voir `src/app/i18n.ts`.

## Règles de contribution au code

- Respecter la séparation des couches (`domain` / `application` / `infrastructure`) — voir
  [docs/02-architecture.md](docs/02-architecture.md). `wg-domain` et `wg-application` n'importent jamais
  `std::fs`/`tokio::fs` directement ; c'est vérifié mécaniquement par `xtask check-fs-boundary`.
- Pas de `unwrap()`/`expect()`/`panic!()` en dehors des tests — toujours `Result`/`Option` avec des erreurs
  typées (`thiserror` dans le domaine, `anyhow` aux frontières).
- Un module public documenté (`///`), un algorithme complexe explique le *pourquoi*, pas le *quoi*.
- Commits logiques et atomiques, jamais de commit géant mélangeant plusieurs sujets.

## Ajouter un écosystème de règles

Voir [docs/guides/authoring-ecosystem-rules.md](docs/guides/authoring-ecosystem-rules.md) (rédigé en
Phase 2) — l'objectif est qu'un contributeur puisse ajouter un écosystème en ajoutant uniquement un fichier
YAML dans `rules/ecosystems/`, sans toucher à `crates/wg-domain` ni `crates/wg-infra-rules`.

## Utiliser l'application

Voir [docs/guides/user-guide.md](docs/guides/user-guide.md) pour l'installation, le premier scan, les
niveaux de risque et la restauration depuis la corbeille système.

## Sécurité

Toute vulnérabilité doit être signalée selon [SECURITY.md](SECURITY.md), pas via une issue publique.
