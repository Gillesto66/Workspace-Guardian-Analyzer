//! `InMemoryFileSystem` et générateurs de fixtures synthétiques, partagés par les tests unitaires de
//! `wg-application`, les tests d'intégration de parité de `wg-infra-fs`, et `xtask bench-scan`
//! (docs/02-architecture.md §4.6, docs/07-tests-acceptation.md §4).

pub mod fixture_presets;
pub mod in_memory_fs;
pub mod synthetic_tree;
