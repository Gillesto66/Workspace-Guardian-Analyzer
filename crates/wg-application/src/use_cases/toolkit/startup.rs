//! Programmes au démarrage : désactivation réversible (marqueur "approuvé" de Windows, l'entrée n'est
//! jamais supprimée), comme le Gestionnaire des tâches.

use std::sync::Arc;

use wg_domain::ports::{StartupPort, ToolkitJournalPort};
use wg_domain::toolkit::actions::StartupEntry;
use wg_domain::toolkit::journal::{ToolkitJournalEntry, ToolkitOperationKind};

use super::record;
use crate::errors::ApplicationResult;

pub struct ManageStartupUseCase {
    startup: Arc<dyn StartupPort>,
    journal: Arc<dyn ToolkitJournalPort>,
}

impl ManageStartupUseCase {
    pub fn new(startup: Arc<dyn StartupPort>, journal: Arc<dyn ToolkitJournalPort>) -> Self {
        Self { startup, journal }
    }

    pub async fn list(&self) -> ApplicationResult<Vec<StartupEntry>> {
        Ok(self.startup.list().await?)
    }

    pub async fn set_enabled(&self, entry_id: &str, enabled: bool) -> ApplicationResult<()> {
        let result = self.startup.set_enabled(entry_id, enabled).await;
        record(
            &self.journal,
            ToolkitJournalEntry::new(
                ToolkitOperationKind::Startup,
                entry_id,
                result.as_ref().map_or_else(ToString::to_string, |()| {
                    if enabled { "activé" } else { "désactivé" }.to_string()
                }),
                result.is_ok(),
            ),
        );
        Ok(result?)
    }
}
