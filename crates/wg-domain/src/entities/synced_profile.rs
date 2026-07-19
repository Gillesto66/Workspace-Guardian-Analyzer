use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::entities::ScanProfile;

/// Version courante du format `SyncedProfile` (docs/09-roadmap-v2.md Phase 13, docs/adr/0011). Un profil
/// dont `format_version` diffère est rejeté explicitement — jamais interprété au mieux, jamais appliqué
/// partiellement (jalon mesurable de la Phase 13).
pub const CURRENT_SYNCED_PROFILE_VERSION: u32 = 1;

/// Fichier brut du répertoire de règles utilisateur (docs/05-moteur-regles.md §6) : une règle d'écosystème
/// YAML, ou la surcouche spéciale `heuristics.yaml` — jamais interprété ici, un simple porteur de données
/// pour le transport (la validation/le parsing restent la responsabilité de `RulesRepositoryPort` au
/// chargement, inchangée).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleFile {
    pub name: String,
    pub contents: String,
}

/// Profil utilisateur exportable/importable d'une machine à l'autre (docs/09-roadmap-v2.md Phase 13) :
/// exclusions, favoris, profils de scan (Phase 10) et règles utilisateur personnelles — exactement les 4
/// éléments cités par le jalon, jamais `enabled_plugins`/`report_branding` (docs/adr/0011).
///
/// `integrity_hash` est une somme de contrôle BLAKE3 (calculée par `wg-application::SyncProfileUseCase`,
/// jamais ici — ce type reste un porteur de données pur, sans dépendance à `blake3`), pas une signature
/// cryptographique PKI : elle détecte la corruption accidentelle du fichier, pas une falsification
/// malveillante délibérée (docs/adr/0011).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncedProfile {
    pub format_version: u32,
    pub exported_at: DateTime<Utc>,
    pub favorites: Vec<PathBuf>,
    pub permanent_exclusions: Vec<PathBuf>,
    pub scan_profiles: Vec<ScanProfile>,
    pub rule_files: Vec<RuleFile>,
    pub integrity_hash: String,
}
