//! Linux / macOS : santé système, poids de répertoire et caches (développement, miniatures) sont pris en
//! charge ; les fonctions propres à Windows (registre, services, Store, maintenance) renvoient
//! `DomainError::Unsupported` plutôt qu'un comportement approximatif.

use std::path::PathBuf;

use directories::BaseDirs;
use wg_domain::errors::DomainError;
use wg_domain::toolkit::space::SpaceCategory;
use wg_domain::toolkit::system::SecurityStatus;

use crate::space::{TargetSpec, Totals};

pub fn system_root() -> PathBuf {
    PathBuf::from("/")
}

pub fn security_status() -> SecurityStatus {
    SecurityStatus {
        pending_reboot: Some(std::path::Path::new("/var/run/reboot-required").exists()),
        ..SecurityStatus::default()
    }
}

pub fn space_targets() -> Vec<TargetSpec> {
    let Some(base) = BaseDirs::new() else {
        return Vec::new();
    };
    vec![TargetSpec::folders(
        "thumbnail-cache",
        SpaceCategory::SystemCache,
        "Miniatures",
        "Aperçus d'images régénérés automatiquement.",
        vec![base.cache_dir().join("thumbnails")],
    )]
}

pub fn recycle_bin_totals() -> Option<Totals> {
    None
}

pub fn empty_recycle_bin() -> Result<(), DomainError> {
    Err(unsupported())
}

pub fn purge_elevated(_specs: &[&TargetSpec]) -> Result<(), DomainError> {
    Err(unsupported())
}

pub fn unsupported() -> DomainError {
    DomainError::Unsupported {
        feature: "fonction réservée à Windows".to_string(),
    }
}
