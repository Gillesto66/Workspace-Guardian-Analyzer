//! Use Case de gestion du modèle de rapport personnalisé (docs/09-roadmap-v2.md Phase 10) : persistance
//! via `ConfigRepositoryPort` (`AppConfig.report_branding`), même principe que `ManageFavoritesUseCase`.

use std::sync::Arc;

use wg_domain::ports::{ConfigRepositoryPort, ReportBranding};

use crate::errors::ApplicationResult;

pub struct ManageReportBrandingUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
}

impl ManageReportBrandingUseCase {
    pub fn new(config: Arc<dyn ConfigRepositoryPort>) -> Self {
        Self { config }
    }

    pub fn get(&self) -> ApplicationResult<ReportBranding> {
        Ok(self.config.load()?.report_branding.unwrap_or_default())
    }

    pub fn set(&self, branding: ReportBranding) -> ApplicationResult<ReportBranding> {
        let mut config = self.config.load()?;
        config.report_branding = Some(branding.clone());
        self.config.save(&config)?;
        Ok(branding)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use wg_domain::errors::DomainError;
    use wg_domain::ports::AppConfig;

    use super::*;

    #[derive(Default)]
    struct InMemoryConfig {
        config: StdMutex<AppConfig>,
    }

    impl ConfigRepositoryPort for InMemoryConfig {
        fn load(&self) -> Result<AppConfig, DomainError> {
            Ok(self.config.lock().unwrap().clone())
        }

        fn save(&self, config: &AppConfig) -> Result<(), DomainError> {
            *self.config.lock().unwrap() = config.clone();
            Ok(())
        }
    }

    #[test]
    fn defaults_to_no_branding() {
        let use_case = ManageReportBrandingUseCase::new(Arc::new(InMemoryConfig::default()));

        assert_eq!(use_case.get().unwrap(), ReportBranding::default());
    }

    #[test]
    fn setting_branding_persists_it() {
        let use_case = ManageReportBrandingUseCase::new(Arc::new(InMemoryConfig::default()));
        let branding = ReportBranding {
            header_html: Some("<p>Équipe Plateforme</p>".to_string()),
            footer_html: None,
        };

        use_case.set(branding.clone()).unwrap();

        assert_eq!(use_case.get().unwrap(), branding);
    }
}
