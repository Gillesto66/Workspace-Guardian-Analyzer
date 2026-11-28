//! Applications installées : inventaire et lancement du désinstalleur officiel.

use std::sync::Arc;

use wg_domain::ports::{InstalledAppsPort, ToolkitJournalPort};
use wg_domain::toolkit::actions::InstalledAppInfo;
use wg_domain::toolkit::journal::{ToolkitJournalEntry, ToolkitOperationKind};

use super::record;
use crate::errors::ApplicationResult;

pub struct ManageInstalledAppsUseCase {
    apps: Arc<dyn InstalledAppsPort>,
    journal: Arc<dyn ToolkitJournalPort>,
}

impl ManageInstalledAppsUseCase {
    pub fn new(apps: Arc<dyn InstalledAppsPort>, journal: Arc<dyn ToolkitJournalPort>) -> Self {
        Self { apps, journal }
    }

    /// Applications triées par taille décroissante (taille inconnue en dernier), puis par nom.
    pub async fn list(&self) -> ApplicationResult<Vec<InstalledAppInfo>> {
        let mut apps = self.apps.list().await?;
        apps.sort_by(|left, right| {
            right
                .estimated_size_bytes
                .cmp(&left.estimated_size_bytes)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        Ok(apps)
    }

    pub async fn uninstall(&self, app_id: &str) -> ApplicationResult<()> {
        let result = self.apps.uninstall(app_id).await;
        record(
            &self.journal,
            ToolkitJournalEntry::new(
                ToolkitOperationKind::AppUninstall,
                app_id,
                result
                    .as_ref()
                    .map_or_else(ToString::to_string, |()| "désinstalleur lancé".to_string()),
                result.is_ok(),
            ),
        );
        Ok(result?)
    }
}
