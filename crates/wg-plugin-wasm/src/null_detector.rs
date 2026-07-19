//! Détecteur inerte (`Null Object`, docs/adr/0009) : aucun plugin, `detect` retourne toujours une liste
//! vide. Utilisé par les composition roots quand `WasmPluginDetector::load_from_dir` échoue (moteur
//! wasmtime indisponible, répertoire illisible) — Tier 2 doit se dégrader proprement, jamais empêcher le
//! reste de l'application de démarrer (même principe que les autres ports : fichier de règles/config
//! absent ou invalide n'est jamais fatal).

use std::path::Path;

use wg_domain::entities::EntryInfo;
use wg_domain::errors::DomainError;
use wg_domain::ports::{PluginDescriptor, PluginDetectorPort, PluginEcosystemMatch};

#[derive(Debug, Default, Clone, Copy)]
pub struct NullPluginDetector;

impl PluginDetectorPort for NullPluginDetector {
    fn list_plugins(&self) -> Result<Vec<PluginDescriptor>, DomainError> {
        Ok(Vec::new())
    }

    fn detect(
        &self,
        _dir: &Path,
        _entries: &[EntryInfo],
    ) -> Result<Vec<PluginEcosystemMatch>, DomainError> {
        Ok(Vec::new())
    }

    fn set_enabled(&self, _ids: Vec<String>) {}
}
