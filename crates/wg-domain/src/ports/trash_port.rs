use std::path::{Path, PathBuf};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::errors::DomainError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrashReceipt {
    pub moved_paths: Vec<PathBuf>,
    pub moved_at: DateTime<Utc>,
}

/// Résultat de la localisation d'un élément dans la corbeille système à partir de son chemin d'origine
/// (Phase 14, docs/adr/0012) — jamais une opération d'ouverture d'explorateur elle-même : une donnée pure,
/// l'effet de bord GUI reste la responsabilité de la couche Tauri (`wg-cli` dépend aussi de `TrashPort`,
/// sans jamais dépendre de Tauri).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TrashLocation {
    /// Chemin réel, actuellement existant, de l'élément dans la corbeille.
    ExactItem(PathBuf),
    /// Localisation précise non garantie sur cet OS (docs/adr/0012) — seule la racine de la corbeille
    /// système peut être ouverte, jamais un échec silencieux.
    TrashRootOnly(PathBuf),
    /// Aucune correspondance trouvée (déjà purgé de la corbeille, ou jamais déplacé par cette
    /// installation) — un état légitime, jamais une erreur.
    NotFound,
}

/// Adaptateur de suppression sécurisée (docs/02-architecture.md §9, Phase 6). Défini dès la Phase 0 aux
/// côtés de `FileSystemPort` car les deux forment ensemble l'intégralité de la surface d'écriture
/// disque (docs/04-modele-donnees.md §7) ; son implémentation concrète (`wg-infra-trash`) arrive en
/// Phase 6.
#[async_trait]
pub trait TrashPort: Send + Sync {
    fn is_available_for(&self, path: &Path) -> bool;
    async fn move_to_trash(&self, paths: &[PathBuf]) -> Result<TrashReceipt, DomainError>;
    async fn delete_permanently(&self, paths: &[PathBuf]) -> Result<(), DomainError>;

    /// Localise un élément précédemment déplacé vers la corbeille (Phase 14, docs/adr/0012) — méthode
    /// additive à défaut : un adaptateur qui n'a rien de réel à localiser (`InMemoryFileSystem`,
    /// `DryRunFileSystemDecorator`, qui ne déplacent jamais rien pour de vrai) reste conforme sans rien
    /// changer.
    async fn locate_in_trash(&self, _original_path: &Path) -> Result<TrashLocation, DomainError> {
        Ok(TrashLocation::NotFound)
    }
}
