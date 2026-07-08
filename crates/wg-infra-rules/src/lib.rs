//! Adaptateur `RulesRepositoryPort` : chargement des 11 règles bundled (embarquées au build) fusionnées
//! avec une surcouche utilisateur optionnelle, validées contre le schéma
//! `rules/schema/ecosystem-rule.schema.json` (docs/05-moteur-regles.md §6, docs/06-roadmap.md Phase 2).

pub mod embedded;
pub mod heuristics_loader;
mod rule_merge;
pub mod yaml_loader;

pub use yaml_loader::YamlRulesRepository;
