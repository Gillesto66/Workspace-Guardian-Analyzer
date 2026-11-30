//! Services Windows. Seuls les services de la liste blanche "optionnels" peuvent changer de mode de
//! démarrage : modifier un service système arbitraire peut rendre la machine non démarrable, ce que
//! Workspace Guardian ne propose jamais (CLAUDE.md, section Sécurité).

use std::sync::Arc;

use wg_domain::errors::DomainError;
use wg_domain::ports::{ServicesPort, ToolkitJournalPort};
use wg_domain::toolkit::actions::{ServiceInfo, ServiceStartMode};
use wg_domain::toolkit::journal::{ToolkitJournalEntry, ToolkitOperationKind};

use super::record;
use crate::errors::ApplicationResult;

pub struct ManageServicesUseCase {
    services: Arc<dyn ServicesPort>,
    journal: Arc<dyn ToolkitJournalPort>,
}

impl ManageServicesUseCase {
    pub fn new(services: Arc<dyn ServicesPort>, journal: Arc<dyn ToolkitJournalPort>) -> Self {
        Self { services, journal }
    }

    /// Services optionnels d'abord, puis par nom affiché.
    pub async fn list(&self, optional_only: bool) -> ApplicationResult<Vec<ServiceInfo>> {
        let mut services: Vec<ServiceInfo> = self
            .services
            .list()
            .await?
            .into_iter()
            .filter(|service| !optional_only || service.optional)
            .collect();
        services.sort_by(|left, right| {
            right
                .optional
                .cmp(&left.optional)
                .then_with(|| left.display_name.cmp(&right.display_name))
        });
        Ok(services)
    }

    pub async fn set_start_mode(
        &self,
        name: &str,
        mode: ServiceStartMode,
    ) -> ApplicationResult<()> {
        let services = self.services.list().await?;
        let service = services
            .iter()
            .find(|service| service.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| DomainError::UnknownItem {
                id: name.to_string(),
            })?;
        if !service.optional || mode == ServiceStartMode::Other {
            return Err(DomainError::Unsupported {
                feature: format!("modification du service système « {name} »"),
            }
            .into());
        }

        let result = self.services.set_start_mode(&service.name, mode).await;
        record(
            &self.journal,
            ToolkitJournalEntry::new(
                ToolkitOperationKind::Service,
                &service.name,
                result
                    .as_ref()
                    .map_or_else(ToString::to_string, |()| format!("{mode:?}")),
                result.is_ok(),
            ),
        );
        Ok(result?)
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use wg_domain::toolkit::actions::ServiceStatus;

    use super::super::test_support::MemoryJournal;
    use super::*;

    struct FakeServices;

    fn service(name: &str, optional: bool) -> ServiceInfo {
        ServiceInfo {
            name: name.to_string(),
            display_name: name.to_string(),
            status: ServiceStatus::Running,
            start_mode: ServiceStartMode::Automatic,
            optional,
            hint: None,
        }
    }

    #[async_trait]
    impl ServicesPort for FakeServices {
        async fn list(&self) -> Result<Vec<ServiceInfo>, DomainError> {
            Ok(vec![service("RpcSs", false), service("DiagTrack", true)])
        }

        async fn set_start_mode(&self, _: &str, _: ServiceStartMode) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn refuses_to_touch_a_non_optional_system_service() {
        let journal = Arc::new(MemoryJournal::default());
        let use_case = ManageServicesUseCase::new(Arc::new(FakeServices), journal.clone());

        assert!(use_case
            .set_start_mode("RpcSs", ServiceStartMode::Disabled)
            .await
            .is_err());
        assert!(journal.snapshot().is_empty());

        use_case
            .set_start_mode("diagtrack", ServiceStartMode::Disabled)
            .await
            .unwrap();
        assert_eq!(journal.snapshot()[0].target_id, "DiagTrack");
    }

    #[tokio::test]
    async fn optional_services_are_listed_first() {
        let use_case =
            ManageServicesUseCase::new(Arc::new(FakeServices), Arc::new(MemoryJournal::default()));
        let services = use_case.list(false).await.unwrap();
        assert_eq!(services[0].name, "DiagTrack");
    }
}
