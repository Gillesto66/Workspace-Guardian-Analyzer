//! "Vérifier l'état de mon PC". Programmes au démarrage et espace récupérable sont collectés en
//! parallèle après l'instantané système, et l'échec d'une collecte secondaire
//! dégrade le contrôle correspondant en `Unknown` au lieu de faire échouer tout le bilan.

use std::sync::Arc;

use chrono::Utc;
use wg_domain::ports::{SpaceReclaimPort, StartupPort, SystemInfoPort};
use wg_domain::toolkit::health::{evaluate_health, HealthReport, HealthSignals};
use wg_domain::toolkit::space::total_size;

use crate::errors::ApplicationResult;

pub struct CheckPcHealthUseCase {
    system_info: Arc<dyn SystemInfoPort>,
    startup: Arc<dyn StartupPort>,
    space: Arc<dyn SpaceReclaimPort>,
}

impl CheckPcHealthUseCase {
    pub fn new(
        system_info: Arc<dyn SystemInfoPort>,
        startup: Arc<dyn StartupPort>,
        space: Arc<dyn SpaceReclaimPort>,
    ) -> Self {
        Self {
            system_info,
            startup,
            space,
        }
    }

    pub async fn execute(&self) -> ApplicationResult<HealthReport> {
        // L'instantané passe en premier : son échantillon CPU serait faussé par les threads de parcours
        // disque de la mesure d'espace s'ils tournaient en même temps.
        let snapshot = self.system_info.snapshot().await;
        let (startup, space) = tokio::join!(self.startup.list(), self.space.measure(false));

        let signals = HealthSignals {
            startup_enabled_count: startup
                .map(|entries| entries.iter().filter(|entry| entry.enabled).count())
                .inspect_err(|error| tracing::warn!(%error, "programmes au démarrage illisibles"))
                .ok(),
            reclaimable_bytes: space
                .map(|targets| total_size(&targets))
                .inspect_err(|error| tracing::warn!(%error, "mesure de l'espace impossible"))
                .ok(),
        };

        Ok(evaluate_health(snapshot?, signals, Utc::now()))
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use wg_domain::errors::DomainError;
    use wg_domain::toolkit::actions::{StartupEntry, StartupScope};
    use wg_domain::toolkit::health::{HealthCheckId, HealthStatus};
    use wg_domain::toolkit::space::{SpaceReclaimOutcome, SpaceTarget};
    use wg_domain::toolkit::system::{SecurityStatus, SystemSnapshot};

    use super::*;

    struct FakeSystem;
    struct FakeStartup(usize);
    struct FailingSpace;

    #[async_trait]
    impl SystemInfoPort for FakeSystem {
        async fn snapshot(&self) -> Result<SystemSnapshot, DomainError> {
            Ok(SystemSnapshot {
                os_name: "Test".to_string(),
                os_version: "1".to_string(),
                hostname: "h".to_string(),
                cpu_brand: "c".to_string(),
                cpu_cores: 4,
                cpu_usage_percent: 1.0,
                memory_total_bytes: 100,
                memory_used_bytes: 10,
                uptime_seconds: 10,
                disks: Vec::new(),
                security: SecurityStatus::default(),
            })
        }
    }

    #[async_trait]
    impl StartupPort for FakeStartup {
        async fn list(&self) -> Result<Vec<StartupEntry>, DomainError> {
            Ok((0..self.0)
                .map(|index| StartupEntry {
                    id: index.to_string(),
                    name: index.to_string(),
                    command: String::new(),
                    scope: StartupScope::CurrentUser,
                    enabled: index % 2 == 0,
                    requires_admin: false,
                })
                .collect())
        }

        async fn set_enabled(&self, _: &str, _: bool) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[async_trait]
    impl SpaceReclaimPort for FailingSpace {
        async fn measure(&self, _: bool) -> Result<Vec<SpaceTarget>, DomainError> {
            Err(DomainError::Unsupported {
                feature: "space".to_string(),
            })
        }

        async fn reclaim(&self, _: &[String]) -> Result<Vec<SpaceReclaimOutcome>, DomainError> {
            Err(DomainError::Unsupported {
                feature: "space".to_string(),
            })
        }
    }

    #[tokio::test]
    async fn counts_only_enabled_startup_entries_and_degrades_failed_collections() {
        let use_case = CheckPcHealthUseCase::new(
            Arc::new(FakeSystem),
            Arc::new(FakeStartup(25)),
            Arc::new(FailingSpace),
        );
        let report = use_case.execute().await.unwrap();

        let startup = report
            .checks
            .iter()
            .find(|check| check.id == HealthCheckId::StartupLoad)
            .unwrap();
        assert_eq!(startup.status, HealthStatus::Warning);

        let space = report
            .checks
            .iter()
            .find(|check| check.id == HealthCheckId::ReclaimableSpace)
            .unwrap();
        assert_eq!(space.status, HealthStatus::Unknown);
    }
}
