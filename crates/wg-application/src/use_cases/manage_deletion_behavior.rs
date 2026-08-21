//! Use Case de gestion de la préférence globale de suppression (V3 Axe 4, docs/11-roadmap-v3.md Phase 5) :
//! persistance via `ConfigRepositoryPort` (`AppConfig.default_deletion_behavior`), même pattern que
//! `ManageExclusionsUseCase`.

use std::sync::Arc;

use wg_domain::ports::ConfigRepositoryPort;
use wg_domain::value_objects::DeletionBehavior;

use crate::errors::ApplicationResult;

pub struct ManageDeletionBehaviorUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
}

impl ManageDeletionBehaviorUseCase {
    pub fn new(config: Arc<dyn ConfigRepositoryPort>) -> Self {
        Self { config }
    }

    pub fn get(&self) -> ApplicationResult<DeletionBehavior> {
        Ok(self.config.load()?.default_deletion_behavior)
    }

    pub fn set(&self, behavior: DeletionBehavior) -> ApplicationResult<DeletionBehavior> {
        let mut config = self.config.load()?;
        config.default_deletion_behavior = behavior;
        self.config.save(&config)?;
        Ok(config.default_deletion_behavior)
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
    fn defaults_to_move_to_trash_on_a_fresh_config() {
        let use_case = ManageDeletionBehaviorUseCase::new(Arc::new(InMemoryConfig::default()));
        assert_eq!(use_case.get().unwrap(), DeletionBehavior::MoveToTrash);
    }

    #[test]
    fn setting_a_new_preference_persists_it() {
        let use_case = ManageDeletionBehaviorUseCase::new(Arc::new(InMemoryConfig::default()));

        let saved = use_case.set(DeletionBehavior::AskEveryTime).unwrap();

        assert_eq!(saved, DeletionBehavior::AskEveryTime);
        assert_eq!(use_case.get().unwrap(), DeletionBehavior::AskEveryTime);
    }
}
