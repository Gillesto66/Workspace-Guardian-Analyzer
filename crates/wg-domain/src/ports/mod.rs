//! Ports (traits) du domaine — la seule surface par laquelle Workspace Guardian touche le monde
//! extérieur (système de fichiers, corbeille, règles, configuration, historique, rapports). Voir
//! docs/02-architecture.md §4.6 et docs/04-modele-donnees.md §7.

mod checkpoint_repository_port;
mod config_repository_port;
mod file_system_port;
mod history_repository_port;
mod plugin_detector_port;
mod report_generator_port;
mod rules_repository_port;
mod system_residue_port;
mod toolkit_ports;
mod trash_port;
mod version_control_port;

pub use checkpoint_repository_port::{ScanCheckpointRepositoryPort, ScanCheckpointState};
pub use config_repository_port::{AppConfig, ConfigRepositoryPort};
pub use file_system_port::{FileSystemPort, ScanEventSink};
pub use history_repository_port::{
    CleanupHistoryEntry, CleanupHistoryItem, CleanupOutcome, HistoryFilter, HistoryRepositoryPort,
};
pub use plugin_detector_port::{PluginDescriptor, PluginDetectorPort, PluginEcosystemMatch};
pub use report_generator_port::{ReportBranding, ReportGeneratorPort};
pub use rules_repository_port::RulesRepositoryPort;
pub use system_residue_port::{
    InstalledApplication, ResidueCandidateFolder, SystemResidueDetectorPort,
};
pub use toolkit_ports::{
    DirectorySizePort, InstalledAppsPort, MaintenancePort, MemoryPolicyPort, MemoryPort,
    ServicesPort, SpaceReclaimPort, StartupPort, SystemInfoPort, ToolkitJournalPort, ToolkitPorts,
    TweaksPort,
};
pub use trash_port::{TrashLocation, TrashPort, TrashReceipt};
pub use version_control_port::{TrackingStatus, VersionControlPort};
