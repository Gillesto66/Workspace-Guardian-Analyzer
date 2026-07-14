//! Use Case de gestion des exclusions permanentes (docs/02-architecture.md §7, feature `results`) :
//! persistance via `ConfigRepositoryPort` (`AppConfig.default_scan_options.permanent_exclusions`), prises
//! en compte au scan suivant (`ScanOptions.permanent_exclusions`, doc04 §6) sans redémarrer l'application.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use wg_domain::ports::ConfigRepositoryPort;

use crate::errors::ApplicationResult;

pub struct ManageExclusionsUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
}

impl ManageExclusionsUseCase {
    pub fn new(config: Arc<dyn ConfigRepositoryPort>) -> Self {
        Self { config }
    }

    pub fn list(&self) -> ApplicationResult<Vec<PathBuf>> {
        Ok(self
            .config
            .load()?
            .default_scan_options
            .permanent_exclusions)
    }

    pub fn add(&self, path: PathBuf) -> ApplicationResult<Vec<PathBuf>> {
        let mut config = self.config.load()?;
        if !config
            .default_scan_options
            .permanent_exclusions
            .contains(&path)
        {
            config.default_scan_options.permanent_exclusions.push(path);
        }
        self.config.save(&config)?;
        Ok(config.default_scan_options.permanent_exclusions)
    }

    pub fn remove(&self, path: &Path) -> ApplicationResult<Vec<PathBuf>> {
        let mut config = self.config.load()?;
        config
            .default_scan_options
            .permanent_exclusions
            .retain(|excluded| excluded != path);
        self.config.save(&config)?;
        Ok(config.default_scan_options.permanent_exclusions)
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
    fn adding_an_exclusion_persists_it() {
        let use_case = ManageExclusionsUseCase::new(Arc::new(InMemoryConfig::default()));

        let exclusions = use_case
            .add(PathBuf::from("/workspace/demo/.git"))
            .expect("add must succeed");

        assert_eq!(exclusions, vec![PathBuf::from("/workspace/demo/.git")]);
        assert_eq!(use_case.list().unwrap(), exclusions);
    }

    #[test]
    fn adding_the_same_exclusion_twice_does_not_duplicate_it() {
        let use_case = ManageExclusionsUseCase::new(Arc::new(InMemoryConfig::default()));
        let path = PathBuf::from("/workspace/demo/.git");

        use_case.add(path.clone()).expect("add must succeed");
        let exclusions = use_case.add(path).expect("add must succeed");

        assert_eq!(exclusions.len(), 1);
    }

    #[test]
    fn removing_an_exclusion_drops_it_from_the_list() {
        let use_case = ManageExclusionsUseCase::new(Arc::new(InMemoryConfig::default()));
        let path = PathBuf::from("/workspace/demo/.git");
        use_case.add(path.clone()).expect("add must succeed");

        let exclusions = use_case.remove(&path).expect("remove must succeed");

        assert!(exclusions.is_empty());
    }
}
