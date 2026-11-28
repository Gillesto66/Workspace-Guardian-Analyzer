//! Opérations de maintenance ponctuelles (réparation système, réseau, alimentation, point de
//! restauration). Le catalogue est figé par l'adaptateur ; un identifiant inconnu est refusé ici avant
//! d'atteindre l'adaptateur.

use std::sync::Arc;

use wg_domain::errors::DomainError;
use wg_domain::ports::{MaintenancePort, ToolkitJournalPort};
use wg_domain::toolkit::actions::{ActionPack, MaintenanceDescriptor, MaintenanceOutcome};
use wg_domain::toolkit::journal::{ToolkitJournalEntry, ToolkitOperationKind};

use super::record;
use crate::errors::ApplicationResult;

pub struct RunMaintenanceUseCase {
    maintenance: Arc<dyn MaintenancePort>,
    journal: Arc<dyn ToolkitJournalPort>,
}

impl RunMaintenanceUseCase {
    pub fn new(
        maintenance: Arc<dyn MaintenancePort>,
        journal: Arc<dyn ToolkitJournalPort>,
    ) -> Self {
        Self {
            maintenance,
            journal,
        }
    }

    pub fn catalog(&self, pack: Option<ActionPack>) -> Vec<MaintenanceDescriptor> {
        self.maintenance
            .catalog()
            .into_iter()
            .filter(|action| pack.is_none_or(|pack| action.pack == pack))
            .collect()
    }

    pub async fn run(&self, action_id: &str) -> ApplicationResult<MaintenanceOutcome> {
        if !self
            .maintenance
            .catalog()
            .iter()
            .any(|action| action.id == action_id)
        {
            return Err(DomainError::UnknownItem {
                id: action_id.to_string(),
            }
            .into());
        }

        match self.maintenance.run(action_id).await {
            Ok(outcome) => {
                let detail = match outcome.exit_code {
                    Some(code) => format!("code de sortie {code}"),
                    None => "terminé".to_string(),
                };
                record(
                    &self.journal,
                    ToolkitJournalEntry::new(
                        ToolkitOperationKind::Maintenance,
                        action_id,
                        detail,
                        outcome.success,
                    ),
                );
                Ok(outcome)
            }
            Err(error) => {
                record(
                    &self.journal,
                    ToolkitJournalEntry::new(
                        ToolkitOperationKind::Maintenance,
                        action_id,
                        error.to_string(),
                        false,
                    ),
                );
                Err(error.into())
            }
        }
    }
}
