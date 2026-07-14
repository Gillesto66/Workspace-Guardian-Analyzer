//! Use Case de gestion des favoris (docs/02-architecture.md §7, feature `results`) : persistance via
//! `ConfigRepositoryPort` (`AppConfig.favorites`) pour survivre d'une session à l'autre.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use wg_domain::ports::ConfigRepositoryPort;

use crate::errors::ApplicationResult;

pub struct ManageFavoritesUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
}

impl ManageFavoritesUseCase {
    pub fn new(config: Arc<dyn ConfigRepositoryPort>) -> Self {
        Self { config }
    }

    pub fn list(&self) -> ApplicationResult<Vec<PathBuf>> {
        Ok(self.config.load()?.favorites)
    }

    pub fn add(&self, path: PathBuf) -> ApplicationResult<Vec<PathBuf>> {
        let mut config = self.config.load()?;
        if !config.favorites.contains(&path) {
            config.favorites.push(path);
        }
        self.config.save(&config)?;
        Ok(config.favorites)
    }

    pub fn remove(&self, path: &Path) -> ApplicationResult<Vec<PathBuf>> {
        let mut config = self.config.load()?;
        config.favorites.retain(|favorite| favorite != path);
        self.config.save(&config)?;
        Ok(config.favorites)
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
    fn adding_a_favorite_persists_it() {
        let use_case = ManageFavoritesUseCase::new(Arc::new(InMemoryConfig::default()));

        let favorites = use_case
            .add(PathBuf::from("/workspace/demo/important"))
            .expect("add must succeed");

        assert_eq!(favorites, vec![PathBuf::from("/workspace/demo/important")]);
        assert_eq!(use_case.list().unwrap(), favorites);
    }

    #[test]
    fn adding_the_same_favorite_twice_does_not_duplicate_it() {
        let use_case = ManageFavoritesUseCase::new(Arc::new(InMemoryConfig::default()));
        let path = PathBuf::from("/workspace/demo/important");

        use_case.add(path.clone()).expect("add must succeed");
        let favorites = use_case.add(path).expect("add must succeed");

        assert_eq!(favorites.len(), 1);
    }

    #[test]
    fn removing_a_favorite_drops_it_from_the_list() {
        let use_case = ManageFavoritesUseCase::new(Arc::new(InMemoryConfig::default()));
        let path = PathBuf::from("/workspace/demo/important");
        use_case.add(path.clone()).expect("add must succeed");

        let favorites = use_case.remove(&path).expect("remove must succeed");

        assert!(favorites.is_empty());
    }
}
