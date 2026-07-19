//! Jalon mesurable Phase 13 (docs/09-roadmap-v2.md, docs/adr/0011) : "Un export puis import sur une machine
//! vierge restaure exactement le même comportement de scan (mêmes exclusions, mêmes profils)" et "Un
//! fichier de profil corrompu ou d'une version future incompatible est rejeté avec un message clair, jamais
//! silencieusement partiellement appliqué." Utilise de vrais adaptateurs (`JsonConfigRepository`,
//! `YamlRulesRepository`) sur des répertoires temporaires distincts pour simuler deux machines réelles,
//! jamais des doubles en mémoire — c'est le "bout en bout" explicitement demandé par le jalon.

use std::path::PathBuf;
use std::sync::Arc;

use wg_application::use_cases::SyncProfileUseCase;
use wg_domain::entities::{ScanOptions, ScanProfile};
use wg_domain::ports::{AppConfig, ConfigRepositoryPort, RulesRepositoryPort};
use wg_domain::rules::RuleSet;
use wg_infra_config::JsonConfigRepository;
use wg_infra_rules::YamlRulesRepository;

/// Une "machine" = son propre répertoire de config + son propre répertoire de règles utilisateur, jamais
/// partagés entre deux instances de ce fixture (c'est précisément ce qui distingue "source" de
/// "destination vierge").
struct FakeMachine {
    _config_dir: tempfile::TempDir,
    rules_dir: tempfile::TempDir,
    config: Arc<dyn ConfigRepositoryPort>,
    rules: Arc<YamlRulesRepository>,
}

impl FakeMachine {
    fn new() -> Self {
        let config_dir = tempfile::tempdir().expect("config tempdir");
        let rules_dir = tempfile::tempdir().expect("rules tempdir");
        let config: Arc<dyn ConfigRepositoryPort> = Arc::new(JsonConfigRepository::new(
            config_dir.path().join("config.json"),
        ));
        let rules = Arc::new(YamlRulesRepository::new(Some(
            rules_dir.path().to_path_buf(),
        )));
        Self {
            _config_dir: config_dir,
            rules_dir,
            config,
            rules,
        }
    }

    fn sync_use_case(&self) -> SyncProfileUseCase {
        let rules_repository: Arc<dyn RulesRepositoryPort> = self.rules.clone();
        SyncProfileUseCase::new(self.config.clone(), rules_repository)
    }

    /// Dépose un fichier de règle directement sur disque, exactement comme un utilisateur réel le ferait
    /// avec son propre éditeur de texte — jamais via `import_user_rule_files`, qui est le chemin sous
    /// test, pas un raccourci de fixture.
    fn deposit_custom_rule_file(&self, name: &str, contents: &str) {
        std::fs::write(self.rules_dir.path().join(name), contents).expect("write custom rule file");
    }
}

const CUSTOM_ECOSYSTEM_YAML: &str = r#"
ecosystem:
  id: profile_sync_demo
  name: "Profile Sync Demo"
  version: 1
triggers:
  - file: demo.trigger
targets:
  - id: demo_target
    pattern: demo_target_dir
    kind: directory
    risk: safe
    category: build-cache
    description: "Cible de démonstration pour le test de synchronisation de profil"
"#;

fn has_custom_rule(rule_set: &RuleSet) -> bool {
    rule_set
        .ecosystems
        .iter()
        .any(|rule| rule.ecosystem.id == "profile_sync_demo")
}

#[tokio::test]
async fn export_then_import_on_a_fresh_machine_restores_the_exact_same_scan_behavior() {
    let source = FakeMachine::new();

    let mut config = source
        .config
        .load()
        .expect("load must succeed on an empty config");
    config.favorites = vec![PathBuf::from("/workspace/demo")];
    config.default_scan_options.permanent_exclusions = vec![PathBuf::from("/workspace/demo/.git")];
    config.scan_profiles = vec![ScanProfile {
        name: "Monorepo backend".to_string(),
        roots: vec![PathBuf::from("/workspace/demo")],
        options: ScanOptions {
            follow_symlinks: true,
            ..ScanOptions::default()
        },
    }];
    source.config.save(&config).expect("save must succeed");
    source.deposit_custom_rule_file("custom.yaml", CUSTOM_ECOSYSTEM_YAML);

    let export_use_case = source.sync_use_case();
    let profile = export_use_case.export().expect("export must succeed");
    assert_eq!(profile.rule_files.len(), 1);

    // Round-trip through JSON exactly as `wg profile export`/`import` would (a real transported file, not
    // just an in-memory struct passed directly between the two use cases).
    let serialized = serde_json::to_string_pretty(&profile).unwrap();
    let deserialized: wg_domain::entities::SyncedProfile =
        serde_json::from_str(&serialized).unwrap();

    let destination = FakeMachine::new();
    destination
        .sync_use_case()
        .import(deserialized)
        .expect("import on a fresh machine must succeed");

    let destination_config = destination.config.load().unwrap();
    assert_eq!(destination_config.favorites, config.favorites);
    assert_eq!(
        destination_config.default_scan_options.permanent_exclusions,
        config.default_scan_options.permanent_exclusions
    );
    assert_eq!(destination_config.scan_profiles, config.scan_profiles);

    // The literal milestone: the same scan *behavior*, proven by actually loading the rule set on each
    // machine, not just comparing raw config fields.
    let source_rule_set = source.rules.load_rule_set().unwrap();
    let destination_rule_set = destination.rules.load_rule_set().unwrap();
    assert!(has_custom_rule(&source_rule_set));
    assert!(
        has_custom_rule(&destination_rule_set),
        "the destination machine must load the imported custom rule, not just have the file on disk"
    );
}

#[tokio::test]
async fn importing_a_profile_with_a_tampered_hash_is_rejected_and_leaves_the_destination_untouched()
{
    let source = FakeMachine::new();
    let mut profile = source.sync_use_case().export().unwrap();
    profile.integrity_hash = "not-the-real-hash".to_string();

    let destination = FakeMachine::new();
    let result = destination.sync_use_case().import(profile);

    assert!(result.is_err());
    assert_eq!(
        destination.config.load().unwrap(),
        AppConfig::default(),
        "a rejected import must never modify the destination's configuration"
    );
}

#[tokio::test]
async fn importing_a_profile_from_an_incompatible_future_version_is_rejected_with_a_clear_message()
{
    let source = FakeMachine::new();
    let mut profile = source.sync_use_case().export().unwrap();
    profile.format_version = 42;

    let destination = FakeMachine::new();
    let error = destination.sync_use_case().import(profile).unwrap_err();

    assert!(
        error.to_string().contains("42"),
        "the error must mention the incompatible version found in the file"
    );
    assert_eq!(destination.config.load().unwrap(), AppConfig::default());
}
