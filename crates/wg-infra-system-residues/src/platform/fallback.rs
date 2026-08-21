//! Aucune détection System Plus implémentée sur cet OS pour le moment (docs/11-roadmap-v3.md Phase 6,
//! "commencer avec un périmètre volontairement limité") : une liste vide, jamais une supposition non
//! vérifiée — mission V3 §9 ("le moteur doit rechercher des preuves avant toute classification"). Un
//! Linux/macOS réel (XDG, gestionnaires de paquets) est un second temps explicitement prévu par la
//! roadmap, pas un oubli.

use wg_domain::errors::DomainError;
use wg_domain::ports::{InstalledApplication, ResidueCandidateFolder};

pub fn list_candidate_folders() -> Result<Vec<ResidueCandidateFolder>, DomainError> {
    Ok(Vec::new())
}

pub fn list_installed_applications() -> Result<Vec<InstalledApplication>, DomainError> {
    Ok(Vec::new())
}
