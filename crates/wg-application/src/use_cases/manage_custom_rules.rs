//! Use Case CRUD des règles Custom Cleanup (V3, docs/11-roadmap-v3.md Phase 7) — persistance via
//! `ConfigRepositoryPort` (`AppConfig.custom_rules`), même pattern que `ManageScanProfilesUseCase`.
//! Protection non contournable (mission V3 §10) : une règle dont un emplacement est une racine système
//! critique est refusée dès la sauvegarde, jamais seulement avertie puis acceptée.

use std::sync::Arc;

use wg_domain::entities::CustomRule;
use wg_domain::ports::ConfigRepositoryPort;
use wg_domain::services::is_system_critical_path;

use crate::errors::{ApplicationError, ApplicationResult};

/// Résolution du dossier utilisateur courant (V3 §10) — seule fonction de ce fichier à toucher
/// l'environnement, isolée ici pour que le reste du Use Case et `is_system_critical_path` (domaine)
/// restent déterministes et testables sans dépendre du poste d'exécution.
fn current_home_dir() -> Option<std::path::PathBuf> {
    directories::UserDirs::new().map(|dirs| dirs.home_dir().to_path_buf())
}

pub struct ManageCustomRulesUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
}

impl ManageCustomRulesUseCase {
    pub fn new(config: Arc<dyn ConfigRepositoryPort>) -> Self {
        Self { config }
    }

    pub fn list(&self) -> ApplicationResult<Vec<CustomRule>> {
        Ok(self.config.load()?.custom_rules)
    }

    /// Crée ou remplace (par `id`) une règle. Refuse toute règle dont au moins un emplacement est une
    /// racine système critique — jamais une simple validation d'affichage côté UI, contournable en
    /// modifiant la requête envoyée au backend (mission V3 §10).
    pub fn save(&self, rule: CustomRule) -> ApplicationResult<Vec<CustomRule>> {
        let home_dir = current_home_dir();
        if let Some(critical_path) = rule
            .locations
            .iter()
            .find(|location| is_system_critical_path(location, home_dir.as_deref()))
        {
            return Err(ApplicationError::msg(format!(
                "emplacement refusé : « {} » est une racine système protégée",
                critical_path.display()
            )));
        }
        if rule.locations.is_empty() {
            return Err(ApplicationError::msg(
                "une règle Custom Cleanup doit cibler au moins un emplacement explicite",
            ));
        }

        let mut config = self.config.load()?;
        config
            .custom_rules
            .retain(|existing| existing.id != rule.id);
        config.custom_rules.push(rule);
        self.config.save(&config)?;
        Ok(config.custom_rules)
    }

    pub fn delete(&self, id: &str) -> ApplicationResult<Vec<CustomRule>> {
        let mut config = self.config.load()?;
        config.custom_rules.retain(|rule| rule.id != id);
        self.config.save(&config)?;
        Ok(config.custom_rules)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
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

    fn rule(id: &str, location: &str) -> CustomRule {
        CustomRule {
            id: id.to_string(),
            name: format!("rule {id}"),
            extensions: vec!["log".to_string()],
            min_size_bytes: None,
            min_age_days: None,
            locations: vec![PathBuf::from(location)],
        }
    }

    #[test]
    fn saving_a_rule_with_a_legitimate_location_persists_it() {
        let use_case = ManageCustomRulesUseCase::new(Arc::new(InMemoryConfig::default()));

        let saved = use_case.save(rule("r1", "/home/someone/project")).unwrap();

        assert_eq!(saved.len(), 1);
        assert_eq!(use_case.list().unwrap(), saved);
    }

    // Chemin critique dépendant de l'OS de compilation — même raison que les tests équivalents de
    // `wg_domain::services::custom_rules` (`is_system_critical_path` est platform-gated : `/etc` n'est
    // jamais dans la liste critique compilée pour Windows, et inversement pour `C:\Windows` sur Unix).
    #[cfg(target_os = "windows")]
    #[test]
    fn saving_a_rule_targeting_a_system_critical_root_is_refused() {
        let use_case = ManageCustomRulesUseCase::new(Arc::new(InMemoryConfig::default()));

        let result = use_case.save(rule("r1", r"C:\Windows"));

        assert!(result.is_err());
        assert!(use_case.list().unwrap().is_empty());
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn saving_a_rule_targeting_a_system_critical_root_is_refused() {
        let use_case = ManageCustomRulesUseCase::new(Arc::new(InMemoryConfig::default()));

        let result = use_case.save(rule("r1", "/etc"));

        assert!(result.is_err());
        assert!(use_case.list().unwrap().is_empty());
    }

    #[test]
    fn saving_a_rule_with_no_locations_is_refused() {
        let use_case = ManageCustomRulesUseCase::new(Arc::new(InMemoryConfig::default()));
        let empty_locations = CustomRule {
            locations: vec![],
            ..rule("r1", "/home/someone/project")
        };

        assert!(use_case.save(empty_locations).is_err());
    }

    #[test]
    fn saving_a_rule_with_an_existing_id_replaces_it_rather_than_duplicating() {
        let use_case = ManageCustomRulesUseCase::new(Arc::new(InMemoryConfig::default()));
        use_case.save(rule("r1", "/home/someone/a")).unwrap();

        let saved = use_case.save(rule("r1", "/home/someone/b")).unwrap();

        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].locations, vec![PathBuf::from("/home/someone/b")]);
    }

    #[test]
    fn deleting_a_rule_removes_it() {
        let use_case = ManageCustomRulesUseCase::new(Arc::new(InMemoryConfig::default()));
        use_case.save(rule("r1", "/home/someone/project")).unwrap();

        let remaining = use_case.delete("r1").unwrap();

        assert!(remaining.is_empty());
    }
}
