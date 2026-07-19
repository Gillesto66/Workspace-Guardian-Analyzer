use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::entities::EntryInfo;
use crate::errors::DomainError;
use crate::rules::CleanupTarget;

/// Métadonnées d'un plugin WASM chargé (docs/adr/0009), affichées telles quelles à l'utilisateur avant
/// activation. `verified` est toujours `false` en l'absence de toute infrastructure de signature — voir
/// docs/adr/0009 "Provenance des plugins" : un avertissement systématique plutôt qu'un oubli silencieux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginDescriptor {
    pub id: String,
    pub name: String,
    pub version: String,
    pub verified: bool,
}

/// Correspondance produite par un plugin Tier 2 (docs/05-moteur-regles.md §2), miroir de
/// `services::rules_engine::EcosystemMatch` (Tier 1) avec une provenance de plugin en plus. Les cibles ont
/// déjà traversé le même garde-fou `HARD_DENYLIST` que le Tier 1 (appliqué par l'implémentation du port,
/// jamais contournable depuis le plugin lui-même).
#[derive(Debug, Clone)]
pub struct PluginEcosystemMatch {
    pub plugin_id: String,
    pub ecosystem_id: String,
    pub root: PathBuf,
    pub trigger_file: PathBuf,
    pub targets: Vec<CleanupTarget>,
}

/// Port du Tier 2 du moteur de règles (docs/adr/0009) : détection avancée par plugin WASM sandboxé,
/// distincte de `RulesRepositoryPort` (Tier 1, données déclaratives pures). Implémenté par `wg-plugin-wasm`
/// (`wasmtime`), jamais par `wg-domain`/`wg-application` eux-mêmes.
pub trait PluginDetectorPort: Send + Sync {
    /// Plugins chargés avec succès, pour affichage dans les Réglages (nom, version, bandeau "non
    /// vérifié") avant toute activation utilisateur.
    fn list_plugins(&self) -> Result<Vec<PluginDescriptor>, DomainError>;

    /// Exécute les plugins activés contre un dossier déjà lu (une seule passe `readdir`, comme le Tier 1
    /// — voir `services::rules_engine::match_directory`). Une erreur de sandbox (trap, import refusé,
    /// module malformé) ne doit jamais paniquer : elle est remontée en `DomainError` et n'affecte que ce
    /// dossier, jamais le reste du scan.
    fn detect(
        &self,
        dir: &Path,
        entries: &[EntryInfo],
    ) -> Result<Vec<PluginEcosystemMatch>, DomainError>;

    /// Met à jour l'ensemble des plugins activés (effet immédiat, docs/adr/0009) — fait partie du port,
    /// pas seulement de l'implémentation concrète, pour que `wg-application` (`ManagePluginsUseCase`)
    /// puisse répercuter une bascule des Réglages sans jamais dépendre de `wg-plugin-wasm` directement
    /// (règle de dépendance de la Clean Architecture, docs/02-architecture.md §1).
    fn set_enabled(&self, ids: Vec<String>);
}
