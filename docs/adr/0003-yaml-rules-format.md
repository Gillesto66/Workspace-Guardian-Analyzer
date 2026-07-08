# ADR 0003 — YAML pour les règles d'écosystème déclaratives

## Statut

Accepté (Phase 0), remplace un choix initial TOML.

## Contexte

Le moteur de règles (docs/05) doit permettre d'ajouter un écosystème sans recompiler ni modifier le cœur,
via des fichiers déclaratifs. Chaque règle contient des listes imbriquées (plusieurs triggers alternatifs,
plusieurs cibles par écosystème). Un contributeur externe doit pouvoir en ajouter un nouveau en suivant un
guide, en moins d'une heure (docs/06/07).

## Décision

Utiliser YAML (`serde_yaml`) plutôt que TOML pour `rules/ecosystems/*.yaml` et `rules/heuristics/*.yaml`.
YAML exprime des listes imbriquées plus lisiblement qu'un TOML équivalent (qui multiplierait les tables
`[[triggers]]`/`[[targets]]`), et c'est un format déjà familier des développeurs ciblés (CI, Kubernetes,
Docker Compose).

**Risque assumé** : `serde_yaml` est en mode maintenance réduite depuis 2024. Mitigation : version épinglée
dans `Cargo.lock`, point de contact confiné à `wg-infra-rules::yaml_loader` (le domaine ne connaît que le
type `RuleSet`, jamais le format source — Dependency Inversion), bascule documentée vers `serde_yml` ou
`saphyr` en cas de blocage futur, sans impact sur `wg-domain`/`wg-application`.

## Conséquences

- `rules/schema/ecosystem-rule.schema.json` documente et valide la forme attendue (`xtask
  validate-rules-schema`), indépendamment du format de sérialisation.
- Les structs Rust (`EcosystemRule`, `TriggerFile`, `CleanupTarget`) reflètent exactement la forme YAML
  existante (wrapper `ecosystem: {id, name, version}`), pas un modèle simplifié.
- Un changement futur de format de sérialisation resterait invisible du domaine et de l'application.
