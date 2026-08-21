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
    /// Résidu d'application détecté par le mode System Plus (V3, docs/adr/0015) : `evidence` décrit
    /// précisément la preuve croisée ayant mené à la détection (mission V3 §9 — jamais une supposition
    /// basée sur le seul nom), `associated_app_name` porte le nom d'application déduit du dossier quand
    /// disponible.
    SystemResidue {
        associated_app_name: Option<String>,
        evidence: String,
    },
    /// Correspond à une règle personnalisée Custom Cleanup (V3, docs/adr/0016) : `rule_id`/`rule_name`
    /// identifient la règle utilisateur ayant produit ce candidat — jamais une origine `EcosystemRule`,
    /// pour que l'historique et l'UI distinguent toujours une règle bundlée d'une règle personnelle.
    CustomRule {
        rule_id: String,
        rule_name: String,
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
    /// Résidu d'application (mode System Plus, V3) — dossier de données orphelin d'une application absente.
    AppResidue,
    Other,
}

/// Les trois modes de nettoyage (V3, docs/11-roadmap-v3.md) — dérivé de `CandidateOrigin`, jamais un champ
/// supplémentaire sur `CleanupCandidate` (aucun appelant existant à migrer, `CandidateOrigin` porte déjà
/// toute l'information nécessaire pour le déterminer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CleanupMode {
    /// Détection contextuelle de projets de développement (Tier 1/2, v1/v2) — le mode historique.
    Developer,
    /// Résidus d'applications/système (V3 Axe System Plus).
    SystemPlus,
    /// Règles définies par l'utilisateur (V3 Axe Custom Cleanup).
    Custom,
}

impl CandidateOrigin {
    /// Détermine le mode de nettoyage correspondant à cette origine (V3, docs/11-roadmap-v3.md) — une
    /// seule fonction pure, jamais dupliquée côté UI ou rapport.
    pub fn mode(&self) -> CleanupMode {
        match self {
            CandidateOrigin::SystemResidue { .. } => CleanupMode::SystemPlus,
            CandidateOrigin::CustomRule { .. } => CleanupMode::Custom,
            CandidateOrigin::EcosystemRule { .. }
            | CandidateOrigin::Heuristic { .. }
            | CandidateOrigin::OrphanHeuristic { .. }
            | CandidateOrigin::RawSizeAggregate
            | CandidateOrigin::PluginRule { .. }
            | CandidateOrigin::DuplicateContent { .. } => CleanupMode::Developer,
        }
    }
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
