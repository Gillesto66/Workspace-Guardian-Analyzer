# ADR 0001 — Clean Architecture via crates Cargo séparées

## Statut

Accepté (Phase 0).

## Contexte

Workspace Guardian doit rester utilisable par plusieurs frontaux (CLI headless, application Tauri, et
potentiellement une future API/version cloud — docs/00 §"Moteur") sans jamais dupliquer la logique métier.
Une séparation uniquement "par convention" (modules dans un seul crate) laisse la porte ouverte à une
dépendance accidentelle du domaine vers l'infrastructure ou l'UI, détectée seulement en revue de code.

## Décision

Adopter une Clean Architecture (ports & adapters) matérialisée par des crates Cargo indépendantes :
`wg-domain` (entités, value objects, ports, services purs), `wg-application` (Use Cases), `wg-infra-*`
(adaptateurs concrets), `wg-cli`/`apps/desktop/src-tauri` (composition roots). La règle de dépendance —
les dépendances de code pointent toujours vers l'intérieur — devient une erreur de compilation
(`cargo tree`, dépendances de crate) plutôt qu'une simple convention de revue.

Écart pragmatique assumé : les ports (traits) sont colocalisés dans `wg-domain` plutôt que dans une crate
séparée, pour éviter un cycle de crates artificiel (les ports référencent des types du domaine).

## Conséquences

- Une dépendance interdite (ex. `wg-domain` important `tokio`) est immédiatement visible dans
  `Cargo.toml`/`cargo tree`, complétée par la fitness function `xtask check-fs-boundary` pour les imports
  de code (`std::fs`, etc., non capturés par les dépendances de crate).
- `wg-domain` et `wg-application` sont testables et utilisables sans démarrer Tauri, ce qui profite
  directement à `wg-cli` et aux tests d'intégration.
- Coût : plus de fichiers `Cargo.toml` à maintenir, compilation initiale légèrement plus longue (mitigé par
  le cache de compilation incrémentale et `Swatinem/rust-cache` en CI).
