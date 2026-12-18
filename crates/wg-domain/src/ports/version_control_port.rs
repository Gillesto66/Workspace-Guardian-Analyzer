//! Port d'interrogation du gestionnaire de versions (docs/adr/0019). Un artefact n'est « régénérable »
//! que s'il n'appartient pas au dépôt : un `node_modules` ou un `dist` versionné est du contenu du projet,
//! quel que soit son nom.

use std::path::PathBuf;

use async_trait::async_trait;

use crate::errors::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackingStatus {
    /// Hors de tout dépôt, ou aucun fichier du chemin n'est suivi.
    NotTracked,
    /// `files` fichiers suivis se trouvent à ce chemin ou dessous.
    Tracked { files: u64 },
    /// Le chemin est dans un dépôt qui n'a pas pu être interrogé : jamais assimilé à `NotTracked`.
    Unknown,
}

#[async_trait]
pub trait VersionControlPort: Send + Sync {
    /// Statut de chaque chemin, dans l'ordre de `paths`. Interrogation par lot : un dépôt qui porte
    /// plusieurs candidats n'est lu qu'une fois.
    async fn tracking_status(&self, paths: &[PathBuf]) -> Result<Vec<TrackingStatus>, DomainError>;
}
