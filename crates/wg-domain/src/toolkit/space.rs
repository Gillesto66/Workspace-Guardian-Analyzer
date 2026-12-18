//! "Libérer de l'espace" : cibles de récupération d'espace hors workspaces (fichiers temporaires, caches
//! Windows, corbeille, caches de développement retéléchargeables).
//!
//! Le domaine ne connaît que des identifiants de cibles : l'adaptateur résout lui-même les chemins à
//! partir de son catalogue figé. Une requête de suppression ne transporte donc jamais un chemin fourni par
//! l'appelant — impossible de détourner l'action vers un dossier arbitraire.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::value_objects::RiskLevel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpaceCategory {
    TemporaryFiles,
    SystemCache,
    BrowserCache,
    RecycleBin,
    DeveloperCache,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceTarget {
    pub id: String,
    pub category: SpaceCategory,
    pub label: String,
    pub description: String,
    pub paths: Vec<PathBuf>,
    pub size_bytes: u64,
    pub file_count: u64,
    pub requires_admin: bool,
    pub risk: RiskLevel,
}

impl SpaceTarget {
    /// Même règle que les candidats de workspace : seul `Safe` est pré-sélectionné.
    pub fn selected_by_default(&self) -> bool {
        self.risk == RiskLevel::Safe && self.size_bytes > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceReclaimOutcome {
    pub target_id: String,
    pub freed_bytes: u64,
    pub deleted_files: u64,
    /// Fichiers verrouillés (en cours d'utilisation) ou inaccessibles, laissés en place.
    pub skipped_files: u64,
    pub success: bool,
    pub message: Option<String>,
}

pub fn total_size(targets: &[SpaceTarget]) -> u64 {
    targets.iter().map(|target| target.size_bytes).sum()
}

pub fn default_selection_size(targets: &[SpaceTarget]) -> u64 {
    targets
        .iter()
        .filter(|target| target.selected_by_default())
        .map(|target| target.size_bytes)
        .sum()
}

/// Garde-fou défensif appliqué par les adaptateurs avant tout vidage : refuse une racine de volume, un
/// chemin relatif ou un chemin trop court (`C:\Users`, `/home`) même si le catalogue en contenait un par
/// erreur.
pub fn is_safe_reclaim_root(path: &std::path::Path) -> bool {
    const MIN_COMPONENTS: usize = 4;
    path.is_absolute() && path.components().count() >= MIN_COMPONENTS
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn target(id: &str, risk: RiskLevel, size: u64) -> SpaceTarget {
        SpaceTarget {
            id: id.to_string(),
            category: SpaceCategory::TemporaryFiles,
            label: id.to_string(),
            description: String::new(),
            paths: Vec::new(),
            size_bytes: size,
            file_count: 1,
            requires_admin: false,
            risk,
        }
    }

    #[test]
    fn only_non_empty_safe_targets_are_preselected() {
        let targets = vec![
            target("temp", RiskLevel::Safe, 100),
            target("empty", RiskLevel::Safe, 0),
            target("dev", RiskLevel::ReviewRecommended, 1000),
        ];
        assert_eq!(total_size(&targets), 1100);
        assert_eq!(default_selection_size(&targets), 100);
    }

    #[cfg(windows)]
    #[test]
    fn rejects_drive_roots_and_shallow_paths_on_windows() {
        assert!(!is_safe_reclaim_root(Path::new("C:\\")));
        assert!(!is_safe_reclaim_root(Path::new("C:\\Users")));
        assert!(is_safe_reclaim_root(Path::new(
            "C:\\Users\\dev\\AppData\\Local\\Temp"
        )));
    }

    #[cfg(not(windows))]
    #[test]
    fn rejects_root_and_shallow_paths_on_unix() {
        assert!(!is_safe_reclaim_root(Path::new("/")));
        assert!(!is_safe_reclaim_root(Path::new("/home/dev")));
        assert!(is_safe_reclaim_root(Path::new("/home/dev/.cache/pip")));
    }

    #[test]
    fn rejects_relative_paths() {
        assert!(!is_safe_reclaim_root(Path::new("a/b/c/d/e")));
    }
}
