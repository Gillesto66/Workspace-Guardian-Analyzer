//! Adaptateurs de la boîte à outils PC (docs/adr/0017-toolkit-pc.md).
//!
//! - multiplateforme : instantané système (`sysinfo`), poids de répertoire, caches de développement ;
//! - Windows : réglages registre réversibles, programmes au démarrage, applications, services,
//!   maintenance, caches système et corbeille, avec élévation UAC regroupée par action ;
//! - autres OS : les capacités propres à Windows renvoient `DomainError::Unsupported`.
//!
//! Même découpage que `wg-infra-fs`/`wg-infra-system-residues` : tout le code spécifique à un OS vit
//! sous `platform/`, jamais de `cfg!` dispersé dans les adaptateurs.

mod directory_size;
mod memory_policy;
mod process;
mod space;
mod system_info;

#[cfg(target_os = "windows")]
#[path = "platform/windows/mod.rs"]
mod platform;

#[cfg(not(target_os = "windows"))]
#[path = "platform/fallback.rs"]
mod platform;

#[cfg(target_os = "windows")]
#[path = "ports_windows.rs"]
mod os_ports;

#[cfg(not(target_os = "windows"))]
#[path = "ports_unsupported.rs"]
mod os_ports;

pub use directory_size::ParallelDirectorySizer;
pub use memory_policy::JsonMemoryPolicy;
pub use os_ports::{
    NativeApps, NativeMaintenance, NativeMemory, NativeServices, NativeStartup, NativeTweaks,
};
pub use space::NativeSpaceReclaimer;
pub use system_info::NativeSystemInfo;

use std::path::PathBuf;
use std::sync::Arc;

use wg_domain::ports::{ToolkitJournalPort, ToolkitPorts};

/// Tous les adaptateurs natifs, autour du journal choisi par la composition root.
pub fn native_ports(journal: Arc<dyn ToolkitJournalPort>) -> ToolkitPorts {
    let memory_policy_path = JsonMemoryPolicy::default_path()
        .unwrap_or_else(|| PathBuf::from("workspace-guardian-memory-policy.json"));
    ToolkitPorts {
        memory: Arc::new(NativeMemory),
        memory_policy: Arc::new(JsonMemoryPolicy::new(memory_policy_path)),
        system_info: Arc::new(NativeSystemInfo),
        space: Arc::new(NativeSpaceReclaimer),
        tweaks: Arc::new(NativeTweaks),
        maintenance: Arc::new(NativeMaintenance),
        startup: Arc::new(NativeStartup),
        apps: Arc::new(NativeApps),
        services: Arc::new(NativeServices),
        directory_size: Arc::new(ParallelDirectorySizer),
        journal,
    }
}
