//! Modèle de règles d'écosystème (Tier 1, docs/05-moteur-regles.md).
//!
//! Ces structs reflètent exactement la forme des fichiers `rules/ecosystems/*.yaml` déjà rédigés et du
//! schéma `rules/schema/ecosystem-rule.schema.json` (wrapper `ecosystem: {id, name, version}` au niveau
//! racine), plutôt que le pseudo-code simplifié — et explicitement illustratif — du doc 04. Le domaine ne
//! connaît que ce type ; le format YAML sous-jacent est un détail confiné à `wg-infra-rules`.

use serde::{Deserialize, Serialize};

use crate::entities::CandidateKind;
use crate::entities::CleanupCategory;
use crate::rules::HeuristicThresholds;
use crate::value_objects::RiskLevel;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcosystemDescriptor {
    pub id: String,
    pub name: String,
    pub version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggerFile {
    pub file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupTarget {
    pub id: String,
    pub pattern: String,
    pub kind: CandidateKind,
    pub risk: RiskLevel,
    pub category: CleanupCategory,
    pub description: String,
}

/// Une règle d'écosystème complète, telle que chargée depuis un unique fichier YAML
/// (`rules/ecosystems/<id>.yaml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcosystemRule {
    pub ecosystem: EcosystemDescriptor,
    pub triggers: Vec<TriggerFile>,
    pub targets: Vec<CleanupTarget>,
}

/// Jeu de règles complet : écosystèmes (Phase 2) + seuils heuristiques (Phase 3), fusion bundled +
/// utilisateur, chargés par `wg-infra-rules`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RuleSet {
    pub ecosystems: Vec<EcosystemRule>,
    pub heuristics: HeuristicThresholds,
}
