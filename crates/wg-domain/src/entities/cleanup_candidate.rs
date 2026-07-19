use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::value_objects::{CandidateId, Confidence, FileSize, RiskLevel};

/// Origine d'un candidat (docs/04-modele-donnees.md §3) : soit une règle d'écosystème (Phase 2), soit un
/// détecteur heuristique (Phase 3), soit un nom reconnu sans trigger corrélé.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CandidateOrigin {
    EcosystemRule {
        ecosystem_id: String,
        trigger_file: PathBuf,
        rule_target_id: String,
    },
    Heuristic {
        detector_id: String,
        matched_signal: String,
    },
    OrphanHeuristic {
        expected_ecosystem_id: String,
    },
    /// Agrégat de taille brut (Phase 1) : sous-répertoire de premier niveau signalé par le pipeline de
    /// scan MVP, avant l'arrivée du moteur de règles contextuelles (Phase 2).
    RawSizeAggregate,
    /// Détecté par un plugin WASM Tier 2 (docs/adr/0009), jamais par le Tier 1 déclaratif — distingué de
    /// `EcosystemRule` pour que l'historique et l'UI puissent toujours indiquer qu'une exécution de code
    /// tiers (sandboxée) est à l'origine du candidat, pas une simple règle de données.
    PluginRule {
        plugin_id: String,
        ecosystem_id: String,
        trigger_file: PathBuf,
        rule_target_id: String,
    },
    /// Doublon de contenu détecté par hash (Phase 11, docs/adr/0010) : `duplicate_of` pointe vers la
    /// copie conservée (jamais candidate elle-même, voir la même ADR sur le choix "conserver la
    /// première par ordre de chemin") — jamais émis pour cette copie conservée, seulement pour les
    /// copies redondantes.
    DuplicateContent {
        content_hash: String,
        duplicate_of: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CandidateKind {
    Directory,
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CleanupCategory {
    Dependencies,
    BuildCache,
    VirtualEnv,
    Logs,
    Archive,
    VideoMedia,
    DatabaseFile,
    SqlDump,
    IsoImage,
    LargeBinary,
    DuplicateFile,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupCandidate {
    pub id: CandidateId,
    pub path: PathBuf,
    pub kind: CandidateKind,
    pub size: FileSize,
    pub origin: CandidateOrigin,
    pub risk: RiskLevel,
    pub confidence: Confidence,
    pub category: CleanupCategory,
    pub last_modified: SystemTime,
    pub description: String,
    pub is_excluded_permanently: bool,
    pub is_favorite: bool,
}
