//! Use Case de gestion des profils de scan (docs/09-roadmap-v2.md Phase 10) : persistance via
//! `ConfigRepositoryPort` (`AppConfig.scan_profiles`), même principe que `ManageFavoritesUseCase`. Un
//! profil n'est qu'un `(name, roots, options)` sauvegardé — l'appliquer revient à passer ces mêmes champs
//! à `ScanWorkspaceUseCase::execute`, sans logique intermédiaire ni mode spécial du moteur de scan.

use std::sync::Arc;

use wg_domain::entities::ScanProfile;
use wg_domain::ports::ConfigRepositoryPort;

use crate::errors::ApplicationResult;

pub struct ManageScanProfilesUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
}

impl ManageScanProfilesUseCase {
    pub fn new(config: Arc<dyn ConfigRepositoryPort>) -> Self {
        Self { config }
    }

    pub fn list(&self) -> ApplicationResult<Vec<ScanProfile>> {
        Ok(self.config.load()?.scan_profiles)
    }

    /// Sauvegarde un profil : un nom déjà existant est remplacé (mise à jour), un nom nouveau s'ajoute —
    /// jamais deux profils portant le même nom.
    pub fn save(&self, profile: ScanProfile) -> ApplicationResult<Vec<ScanProfile>> {
        let mut config = self.config.load()?;
        match config
            .scan_profiles
            .iter_mut()
            .find(|existing| existing.name == profile.name)
        {
            Some(existing) => *existing = profile,
            None => config.scan_profiles.push(profile),
        }
        self.config.save(&config)?;
        Ok(config.scan_profiles)
    }

    pub fn delete(&self, name: &str) -> ApplicationResult<Vec<ScanProfile>> {
        let mut config = self.config.load()?;
        config.scan_profiles.retain(|profile| profile.name != name);
        self.config.save(&config)?;
        Ok(config.scan_profiles)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex as StdMutex;

    use wg_domain::entities::ScanOptions;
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

    fn profile(name: &str) -> ScanProfile {
        ScanProfile {
            name: name.to_string(),
            roots: vec![PathBuf::from("/workspace/demo")],
            options: ScanOptions {
                follow_symlinks: true,
                ..ScanOptions::default()
            },
        }
    }

    #[test]
    fn saving_a_new_profile_adds_it() {
        let use_case = ManageScanProfilesUseCase::new(Arc::new(InMemoryConfig::default()));

        let profiles = use_case.save(profile("Monorepo backend")).unwrap();

        assert_eq!(profiles.len(), 1);
        assert_eq!(use_case.list().unwrap(), profiles);
    }

    #[test]
    fn saving_a_profile_with_an_existing_name_replaces_it_instead_of_duplicating() {
        let use_case = ManageScanProfilesUseCase::new(Arc::new(InMemoryConfig::default()));
        use_case.save(profile("Monorepo backend")).unwrap();

        let mut updated = profile("Monorepo backend");
        updated.options.respect_gitignore = true;
        let profiles = use_case.save(updated).unwrap();

        assert_eq!(profiles.len(), 1);
        assert!(profiles[0].options.respect_gitignore);
    }

    #[test]
    fn deleting_a_profile_removes_it_by_name() {
        let use_case = ManageScanProfilesUseCase::new(Arc::new(InMemoryConfig::default()));
        use_case.save(profile("Monorepo backend")).unwrap();
        use_case.save(profile("Poste perso")).unwrap();

        let profiles = use_case.delete("Monorepo backend").unwrap();

        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Poste perso");
    }
}
