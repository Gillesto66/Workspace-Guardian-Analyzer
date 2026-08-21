use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::entities::{CustomRule, ScanOptions, ScanProfile};
use crate::errors::DomainError;
use crate::ports::ReportBranding;
use crate::value_objects::DeletionBehavior;

/// Configuration persistée de l'application (Phase 6, `wg-infra-config`). `#[serde(default)]` (comme déjà
/// sur `ScanOptions`) : tout nouveau champ additif doit rester lisible depuis un fichier de configuration
/// plus ancien qui ne le connaît pas encore (docs/09-roadmap-v2.md, principe directeur #4).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub default_scan_options: ScanOptions,
    /// Chemins marqués favoris par l'utilisateur (doc 02 §7, feature `results`) — persistés ici plutôt
    /// que dans `CleanupCandidate` (recalculé à chaque scan) pour survivre d'une session à l'autre.
    pub favorites: Vec<PathBuf>,
    /// Identifiants de plugins WASM Tier 2 explicitement activés par l'utilisateur (docs/adr/0009). Vide
    /// par défaut : le Tier 2 est totalement inerte tant que rien n'a été activé — jamais un plugin actif
    /// par surprise après une mise à jour.
    pub enabled_plugins: Vec<String>,
    /// Profils de scan nommés et réutilisables (docs/09-roadmap-v2.md Phase 10) : jeux de `ScanOptions` +
    /// racines, sauvegardés depuis les Réglages pour être réappliqués sans ressaisie manuelle.
    pub scan_profiles: Vec<ScanProfile>,
    /// Modèle de rapport personnalisé (docs/09-roadmap-v2.md Phase 10) : `None` par défaut, le rapport
    /// HTML reste alors strictement identique à la v1 (`generate_html`, jamais `generate_html_with_branding`
    /// appelé sans configuration explicite côté composition root).
    pub report_branding: Option<ReportBranding>,
    /// Préférence globale de suppression (V3 Axe 4, docs/11-roadmap-v3.md Phase 5). Défaut `MoveToTrash` —
    /// comportement V1/V2 préservé pour toute configuration existante désérialisée sans ce champ.
    pub default_deletion_behavior: DeletionBehavior,
    /// Règles Custom Cleanup définies par l'utilisateur (V3, docs/11-roadmap-v3.md Phase 7). Vide par
    /// défaut — jamais une règle active par surprise après une mise à jour.
    pub custom_rules: Vec<CustomRule>,
}

pub trait ConfigRepositoryPort: Send + Sync {
    fn load(&self) -> Result<AppConfig, DomainError>;
    fn save(&self, config: &AppConfig) -> Result<(), DomainError>;
}
