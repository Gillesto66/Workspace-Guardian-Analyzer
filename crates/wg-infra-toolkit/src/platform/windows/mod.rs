//! Implémentation Windows de la boîte à outils. Chaque sous-module couvre une capacité ; `lib.rs` les
//! expose derrière les ports du domaine.

pub mod apps;
pub mod elevation;
pub mod maintenance;
pub mod powershell;
pub mod registry;
pub mod security;
pub mod services;
pub mod space_targets;
pub mod startup;
pub mod tweak_catalog;
pub mod tweaks;

use std::path::PathBuf;

pub use security::security_status;
pub use space_targets::{empty_recycle_bin, purge_elevated, recycle_bin_totals, space_targets};

pub fn system_root() -> PathBuf {
    std::env::var_os("SystemDrive")
        .map(|drive| PathBuf::from(format!("{}\\", drive.to_string_lossy())))
        .unwrap_or_else(|| PathBuf::from("C:\\"))
}
