//! Use Case de gestion des plugins WASM Tier 2 (docs/adr/0009) : liste les plugins découverts par
//! `PluginDetectorPort` et persiste l'ensemble activé dans `AppConfig.enabled_plugins`
//! (`ConfigRepositoryPort`), tout en répercutant la bascule immédiatement sur le détecteur partagé — sans
//! jamais dépendre de `wg-plugin-wasm` directement (le port suffit, Clean Architecture,
//! docs/02-architecture.md §1).

use std::sync::Arc;

use wg_domain::ports::{ConfigRepositoryPort, PluginDescriptor, PluginDetectorPort};

use crate::errors::ApplicationResult;

pub struct ManagePluginsUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
    plugin_detector: Arc<dyn PluginDetectorPort>,
}

impl ManagePluginsUseCase {
    pub fn new(
        config: Arc<dyn ConfigRepositoryPort>,
        plugin_detector: Arc<dyn PluginDetectorPort>,
    ) -> Self {
        Self {
            config,
            plugin_detector,
        }
    }

    /// Plugins découverts (chargés avec succès), qu'ils soient activés ou non — l'UI Réglages affiche
    /// aussi les plugins inactifs, avec leur bandeau "non vérifié" (docs/adr/0009).
    pub fn list_available(&self) -> ApplicationResult<Vec<PluginDescriptor>> {
        Ok(self.plugin_detector.list_plugins()?)
    }

    pub fn list_enabled(&self) -> ApplicationResult<Vec<String>> {
        Ok(self.config.load()?.enabled_plugins)
    }

    /// Remplace l'ensemble des plugins activés : persisté (survit à un redémarrage) et répercuté
    /// immédiatement sur le détecteur partagé (un scan en cours ou futur voit l'effet sans redémarrage).
    pub fn set_enabled(&self, ids: Vec<String>) -> ApplicationResult<Vec<String>> {
        let mut config = self.config.load()?;
        config.enabled_plugins = ids;
        self.config.save(&config)?;
        self.plugin_detector
            .set_enabled(config.enabled_plugins.clone());
        Ok(config.enabled_plugins)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use std::path::Path;
    use wg_domain::entities::EntryInfo;
    use wg_domain::errors::DomainError;
    use wg_domain::ports::{AppConfig, PluginEcosystemMatch};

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

    #[derive(Default)]
    struct FakePluginDetector {
        descriptors: Vec<PluginDescriptor>,
        last_enabled: StdMutex<Vec<String>>,
    }

    impl PluginDetectorPort for FakePluginDetector {
        fn list_plugins(&self) -> Result<Vec<PluginDescriptor>, DomainError> {
            Ok(self.descriptors.clone())
        }

        fn detect(
            &self,
            _dir: &Path,
            _entries: &[EntryInfo],
        ) -> Result<Vec<PluginEcosystemMatch>, DomainError> {
            Ok(Vec::new())
        }

        fn set_enabled(&self, ids: Vec<String>) {
            *self.last_enabled.lock().unwrap() = ids;
        }
    }

    fn descriptor(id: &str) -> PluginDescriptor {
        PluginDescriptor {
            id: id.to_string(),
            name: id.to_string(),
            version: "0.1.0".to_string(),
            verified: false,
        }
    }

    #[test]
    fn listing_available_plugins_delegates_to_the_port() {
        let detector = Arc::new(FakePluginDetector {
            descriptors: vec![descriptor("demo_monorepo")],
            ..Default::default()
        });
        let use_case = ManagePluginsUseCase::new(Arc::new(InMemoryConfig::default()), detector);

        let plugins = use_case.list_available().expect("list must succeed");

        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].id, "demo_monorepo");
    }

    #[test]
    fn enabling_a_plugin_persists_it_and_updates_the_live_detector() {
        let detector = Arc::new(FakePluginDetector::default());
        let use_case =
            ManagePluginsUseCase::new(Arc::new(InMemoryConfig::default()), detector.clone());

        let enabled = use_case
            .set_enabled(vec!["demo_monorepo".to_string()])
            .expect("set_enabled must succeed");

        assert_eq!(enabled, vec!["demo_monorepo".to_string()]);
        assert_eq!(
            use_case.list_enabled().unwrap(),
            vec!["demo_monorepo".to_string()]
        );
        assert_eq!(
            *detector.last_enabled.lock().unwrap(),
            vec!["demo_monorepo".to_string()]
        );
    }

    #[test]
    fn disabling_all_plugins_clears_the_persisted_list() {
        let detector = Arc::new(FakePluginDetector::default());
        let use_case = ManagePluginsUseCase::new(Arc::new(InMemoryConfig::default()), detector);
        use_case
            .set_enabled(vec!["demo_monorepo".to_string()])
            .expect("set_enabled must succeed");

        let enabled = use_case
            .set_enabled(Vec::new())
            .expect("set_enabled must succeed");

        assert!(enabled.is_empty());
        assert!(use_case.list_enabled().unwrap().is_empty());
    }
}
