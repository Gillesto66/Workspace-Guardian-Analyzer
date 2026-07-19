//! Use Case d'export/import de profil (docs/09-roadmap-v2.md Phase 13, docs/adr/0011) : exclusions,
//! favoris, profils de scan et règles utilisateur personnelles, dans un unique `SyncedProfile` versionné et
//! muni d'une somme de contrôle d'intégrité. Composé de `ConfigRepositoryPort` (déjà utilisé par
//! `ManageFavoritesUseCase`/`ManageExclusionsUseCase`/`ManageScanProfilesUseCase`) et de l'extension
//! `RulesRepositoryPort::export_user_rule_files`/`import_user_rule_files` (Phase 13).

use std::sync::Arc;

use chrono::Utc;

use wg_domain::entities::{SyncedProfile, CURRENT_SYNCED_PROFILE_VERSION};
use wg_domain::ports::{ConfigRepositoryPort, RulesRepositoryPort};

use crate::errors::ApplicationResult;

pub struct SyncProfileUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
    rules: Arc<dyn RulesRepositoryPort>,
}

impl SyncProfileUseCase {
    pub fn new(config: Arc<dyn ConfigRepositoryPort>, rules: Arc<dyn RulesRepositoryPort>) -> Self {
        Self { config, rules }
    }

    /// Rassemble l'état courant (config + règles utilisateur) en un `SyncedProfile` prêt à être
    /// sérialisé/transporté par l'appelant (`wg-cli`, même principe que `GenerateReportUseCase` qui
    /// retourne une `String` plutôt que d'écrire lui-même un fichier).
    pub fn export(&self) -> ApplicationResult<SyncedProfile> {
        let config = self.config.load()?;
        let rule_files = self.rules.export_user_rule_files()?;

        let mut profile = SyncedProfile {
            format_version: CURRENT_SYNCED_PROFILE_VERSION,
            exported_at: Utc::now(),
            favorites: config.favorites,
            permanent_exclusions: config.default_scan_options.permanent_exclusions,
            scan_profiles: config.scan_profiles,
            rule_files,
            integrity_hash: String::new(),
        };
        profile.integrity_hash = compute_integrity_hash(&profile)?;
        Ok(profile)
    }

    /// Valide la totalité du profil (version puis intégrité) avant toute écriture — jamais un fichier
    /// corrompu ou d'une version future partiellement appliqué (jalon mesurable de la Phase 13).
    pub fn import(&self, profile: SyncedProfile) -> ApplicationResult<()> {
        if profile.format_version != CURRENT_SYNCED_PROFILE_VERSION {
            anyhow::bail!(
                "profil de version {} incompatible avec cette version de Workspace Guardian (version \
                 attendue : {}) — si ce profil provient d'une version plus récente de l'application, \
                 mettez à jour avant de réessayer",
                profile.format_version,
                CURRENT_SYNCED_PROFILE_VERSION
            );
        }

        let expected_hash = compute_integrity_hash(&SyncedProfile {
            integrity_hash: String::new(),
            ..profile.clone()
        })?;
        if expected_hash != profile.integrity_hash {
            anyhow::bail!(
                "fichier de profil corrompu : la somme de contrôle d'intégrité ne correspond pas au \
                 contenu — import annulé, aucune modification appliquée"
            );
        }

        let mut config = self.config.load()?;
        config.favorites = profile.favorites;
        config.default_scan_options.permanent_exclusions = profile.permanent_exclusions;
        config.scan_profiles = profile.scan_profiles;
        self.config.save(&config)?;
        self.rules.import_user_rule_files(profile.rule_files)?;
        Ok(())
    }
}

/// Somme de contrôle BLAKE3 (hex) de la sérialisation JSON canonique du profil, `integrity_hash` toujours
/// vidé avant hachage (le champ ne peut pas dépendre de lui-même) — détecte la corruption accidentelle,
/// jamais une signature cryptographique au sens PKI (docs/adr/0011).
fn compute_integrity_hash(profile: &SyncedProfile) -> ApplicationResult<String> {
    let bytes = serde_json::to_vec(profile)?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex as StdMutex;

    use wg_domain::entities::{RuleFile, ScanOptions, ScanProfile};
    use wg_domain::errors::DomainError;
    use wg_domain::ports::AppConfig;
    use wg_domain::rules::RuleSet;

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
    struct InMemoryRules {
        files: StdMutex<Vec<RuleFile>>,
    }

    impl RulesRepositoryPort for InMemoryRules {
        fn load_rule_set(&self) -> Result<RuleSet, DomainError> {
            Ok(RuleSet::default())
        }
        fn reload(&self) -> Result<RuleSet, DomainError> {
            Ok(RuleSet::default())
        }
        fn export_user_rule_files(&self) -> Result<Vec<RuleFile>, DomainError> {
            Ok(self.files.lock().unwrap().clone())
        }
        fn import_user_rule_files(&self, files: Vec<RuleFile>) -> Result<(), DomainError> {
            *self.files.lock().unwrap() = files;
            Ok(())
        }
    }

    fn seeded_config() -> Arc<InMemoryConfig> {
        let config = InMemoryConfig::default();
        {
            let mut guard = config.config.lock().unwrap();
            guard.favorites = vec![PathBuf::from("/workspace/demo")];
            guard.default_scan_options.permanent_exclusions =
                vec![PathBuf::from("/workspace/demo/.git")];
            guard.scan_profiles = vec![ScanProfile {
                name: "Monorepo backend".to_string(),
                roots: vec![PathBuf::from("/workspace/demo")],
                options: ScanOptions::default(),
            }];
        }
        Arc::new(config)
    }

    #[test]
    fn export_then_import_restores_the_exact_same_state_on_a_fresh_config() {
        let source_config = seeded_config();
        let source_rules = Arc::new(InMemoryRules::default());
        source_rules.files.lock().unwrap().push(RuleFile {
            name: "custom.yaml".to_string(),
            contents: "ecosystem:\n  id: custom\n".to_string(),
        });
        let export_use_case = SyncProfileUseCase::new(source_config.clone(), source_rules);

        let profile = export_use_case.export().expect("export must succeed");

        let destination_config = Arc::new(InMemoryConfig::default());
        let destination_rules = Arc::new(InMemoryRules::default());
        let import_use_case =
            SyncProfileUseCase::new(destination_config.clone(), destination_rules.clone());
        import_use_case
            .import(profile)
            .expect("import must succeed");

        let source_state = source_config.load().unwrap();
        let destination_state = destination_config.load().unwrap();
        assert_eq!(destination_state.favorites, source_state.favorites);
        assert_eq!(
            destination_state.default_scan_options.permanent_exclusions,
            source_state.default_scan_options.permanent_exclusions
        );
        assert_eq!(destination_state.scan_profiles, source_state.scan_profiles);
        assert_eq!(destination_rules.files.lock().unwrap().len(), 1);
    }

    #[test]
    fn importing_a_tampered_hash_fails_and_never_touches_the_destination() {
        let use_case = SyncProfileUseCase::new(seeded_config(), Arc::new(InMemoryRules::default()));
        let mut profile = use_case.export().unwrap();
        profile.integrity_hash = "tampered".to_string();

        let destination_config = Arc::new(InMemoryConfig::default());
        let import_use_case = SyncProfileUseCase::new(
            destination_config.clone(),
            Arc::new(InMemoryRules::default()),
        );
        let result = import_use_case.import(profile);

        assert!(result.is_err());
        assert_eq!(destination_config.load().unwrap(), AppConfig::default());
    }

    #[test]
    fn importing_an_incompatible_future_version_is_rejected_with_a_clear_message() {
        let use_case = SyncProfileUseCase::new(seeded_config(), Arc::new(InMemoryRules::default()));
        let mut profile = use_case.export().unwrap();
        profile.format_version = 999;
        // Version tampered *before* recomputing would be needed for the hash check to even matter here —
        // the version check must reject first, regardless of hash validity.

        let destination_config = Arc::new(InMemoryConfig::default());
        let import_use_case = SyncProfileUseCase::new(
            destination_config.clone(),
            Arc::new(InMemoryRules::default()),
        );
        let error = import_use_case.import(profile).unwrap_err();

        assert!(error.to_string().contains("999"));
        assert_eq!(destination_config.load().unwrap(), AppConfig::default());
    }
}
