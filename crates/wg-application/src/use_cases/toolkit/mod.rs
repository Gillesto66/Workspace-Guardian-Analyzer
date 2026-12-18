//! Use Cases de la boîte à outils PC (docs/adr/0017-toolkit-pc.md).
//!
//! `wg_domain::ports::ToolkitPorts` regroupe les adaptateurs ; [`ToolkitUseCases::new`] assemble tous les Use Cases en
//! un appel, pour que la CLI et l'application Tauri partagent exactement le même câblage au lieu de le
//! dupliquer dans chaque composition root.

mod apps;
mod directory;
mod free_space;
mod health;
mod maintenance;
mod memory;
mod services;
mod startup;
mod tweaks;

use std::sync::Arc;

use wg_domain::ports::{ToolkitJournalPort, ToolkitPorts};
use wg_domain::toolkit::journal::ToolkitJournalEntry;

use crate::errors::ApplicationResult;

pub use apps::ManageInstalledAppsUseCase;
pub use directory::MeasureDirectoryUseCase;
pub use free_space::FreeSpaceUseCase;
pub use health::CheckPcHealthUseCase;
pub use maintenance::RunMaintenanceUseCase;
pub use memory::{
    AppMemoryView, AutoPassReport, ManageMemoryUseCase, MemoryOverview, RamAction, RamActionKind,
    RamActionOutcome, RamReport,
};
pub use services::ManageServicesUseCase;
pub use startup::ManageStartupUseCase;
pub use tweaks::ManageTweaksUseCase;

pub struct ToolkitUseCases {
    pub check_health: Arc<CheckPcHealthUseCase>,
    pub free_space: Arc<FreeSpaceUseCase>,
    pub tweaks: Arc<ManageTweaksUseCase>,
    pub maintenance: Arc<RunMaintenanceUseCase>,
    pub startup: Arc<ManageStartupUseCase>,
    pub apps: Arc<ManageInstalledAppsUseCase>,
    pub services: Arc<ManageServicesUseCase>,
    pub measure_directory: Arc<MeasureDirectoryUseCase>,
    pub memory: Arc<ManageMemoryUseCase>,
    journal: Arc<dyn ToolkitJournalPort>,
}

impl ToolkitUseCases {
    pub fn new(ports: ToolkitPorts) -> Self {
        Self {
            check_health: Arc::new(CheckPcHealthUseCase::new(
                ports.system_info,
                ports.startup.clone(),
                ports.space.clone(),
            )),
            free_space: Arc::new(FreeSpaceUseCase::new(ports.space, ports.journal.clone())),
            tweaks: Arc::new(ManageTweaksUseCase::new(
                ports.tweaks,
                ports.journal.clone(),
            )),
            maintenance: Arc::new(RunMaintenanceUseCase::new(
                ports.maintenance,
                ports.journal.clone(),
            )),
            startup: Arc::new(ManageStartupUseCase::new(
                ports.startup,
                ports.journal.clone(),
            )),
            apps: Arc::new(ManageInstalledAppsUseCase::new(
                ports.apps,
                ports.journal.clone(),
            )),
            services: Arc::new(ManageServicesUseCase::new(
                ports.services,
                ports.journal.clone(),
            )),
            measure_directory: Arc::new(MeasureDirectoryUseCase::new(ports.directory_size)),
            memory: Arc::new(ManageMemoryUseCase::new(
                ports.memory,
                ports.memory_policy,
                ports.journal.clone(),
            )),
            journal: ports.journal,
        }
    }

    /// Journal complet, le plus récent en premier.
    pub fn journal(&self) -> ApplicationResult<Vec<ToolkitJournalEntry>> {
        let mut entries = self.journal.list()?;
        entries.reverse();
        Ok(entries)
    }
}

/// Une action déjà exécutée sur le système ne doit jamais être présentée comme un échec parce que sa
/// journalisation a échoué (disque plein, fichier verrouillé) : l'erreur est tracée, pas propagée.
fn record(journal: &Arc<dyn ToolkitJournalPort>, entry: ToolkitJournalEntry) {
    if let Err(error) = journal.record(&entry) {
        tracing::warn!(%error, target_id = %entry.target_id, "journalisation de l'action impossible");
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::sync::Mutex;

    use wg_domain::errors::DomainError;
    use wg_domain::ports::ToolkitJournalPort;
    use wg_domain::toolkit::journal::ToolkitJournalEntry;

    #[derive(Default)]
    pub struct MemoryJournal {
        pub entries: Mutex<Vec<ToolkitJournalEntry>>,
    }

    impl MemoryJournal {
        pub fn snapshot(&self) -> Vec<ToolkitJournalEntry> {
            self.entries
                .lock()
                .map(|entries| entries.clone())
                .unwrap_or_default()
        }
    }

    impl ToolkitJournalPort for MemoryJournal {
        fn record(&self, entry: &ToolkitJournalEntry) -> Result<(), DomainError> {
            self.entries
                .lock()
                .map_err(|_| DomainError::Unexpected("verrou".to_string()))?
                .push(entry.clone());
            Ok(())
        }

        fn list(&self) -> Result<Vec<ToolkitJournalEntry>, DomainError> {
            Ok(self.snapshot())
        }
    }
}
