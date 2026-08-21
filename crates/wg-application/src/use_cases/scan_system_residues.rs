//! Use Case du mode System Plus (V3, docs/adr/0015) : énumère les dossiers candidats et les applications
//! installées via `SystemResidueDetectorPort` (I/O), puis délègue toute la classification à la fonction
//! pure `wg_domain::services::system_residues::cross_reference` — même séparation I/O/logique que
//! `ScanWorkspaceUseCase` (`FileSystemPort` + `rules_engine`).

use std::sync::Arc;

use wg_domain::entities::CleanupCandidate;
use wg_domain::ports::SystemResidueDetectorPort;
use wg_domain::services::system_residues::cross_reference;

use crate::errors::ApplicationResult;

pub struct ScanSystemResiduesUseCase {
    detector: Arc<dyn SystemResidueDetectorPort>,
}

impl ScanSystemResiduesUseCase {
    pub fn new(detector: Arc<dyn SystemResidueDetectorPort>) -> Self {
        Self { detector }
    }

    pub async fn execute(&self) -> ApplicationResult<Vec<CleanupCandidate>> {
        let folders = self.detector.list_candidate_folders().await?;
        let installed_apps = self.detector.list_installed_applications().await?;
        Ok(cross_reference(&folders, &installed_apps))
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use wg_domain::errors::DomainError;
    use wg_domain::ports::{InstalledApplication, ResidueCandidateFolder};
    use wg_domain::value_objects::FileSize;

    use super::*;

    struct FakeDetector {
        folders: Vec<ResidueCandidateFolder>,
        installed_apps: Vec<InstalledApplication>,
    }

    #[async_trait]
    impl SystemResidueDetectorPort for FakeDetector {
        async fn list_candidate_folders(&self) -> Result<Vec<ResidueCandidateFolder>, DomainError> {
            Ok(self.folders.clone())
        }

        async fn list_installed_applications(
            &self,
        ) -> Result<Vec<InstalledApplication>, DomainError> {
            Ok(self.installed_apps.clone())
        }
    }

    #[tokio::test]
    async fn combines_both_i_o_calls_through_the_pure_cross_reference_function() {
        let detector = FakeDetector {
            folders: vec![ResidueCandidateFolder {
                path: "/AppData/Local/GhostApp".into(),
                size: FileSize::bytes(2048),
                last_modified: std::time::SystemTime::now(),
            }],
            installed_apps: vec![],
        };
        let use_case = ScanSystemResiduesUseCase::new(Arc::new(detector));

        let matches = use_case.execute().await.expect("execute must succeed");

        assert_eq!(matches.len(), 1);
    }

    #[tokio::test]
    async fn an_installed_application_suppresses_the_matching_candidate() {
        let detector = FakeDetector {
            folders: vec![ResidueCandidateFolder {
                path: "/AppData/Local/RealApp".into(),
                size: FileSize::bytes(2048),
                last_modified: std::time::SystemTime::now(),
            }],
            installed_apps: vec![InstalledApplication {
                display_name: "RealApp".to_string(),
                install_location: None,
            }],
        };
        let use_case = ScanSystemResiduesUseCase::new(Arc::new(detector));

        let matches = use_case.execute().await.expect("execute must succeed");

        assert!(matches.is_empty());
    }
}
