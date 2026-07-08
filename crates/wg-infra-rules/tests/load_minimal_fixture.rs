//! Jalon Phase 0 (docs/06-roadmap.md), étendu en Phase 2 : un fichier YAML de règle minimal (1
//! écosystème factice) est chargé avec succès en tant que règle **utilisateur**, fusionné avec les 11
//! règles bundled, et validé contre le schéma JSON.

use std::fs;
use std::path::PathBuf;

use wg_domain::ports::RulesRepositoryPort;
use wg_infra_rules::YamlRulesRepository;

#[test]
fn user_fixture_is_merged_with_the_11_bundled_ecosystems() {
    let fixture_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/fake_ecosystem.yaml"
    );
    let contents = fs::read_to_string(fixture_path).expect("fixture must exist");

    let user_dir = tempfile::tempdir().expect("tempdir");
    fs::write(user_dir.path().join("fake_ecosystem.yaml"), contents)
        .expect("write fixture into user dir");

    let repository = YamlRulesRepository::new(Some(user_dir.path().to_path_buf()));
    let rule_set = repository
        .load_rule_set()
        .expect("bundled + user rules must load successfully");

    assert_eq!(
        rule_set.ecosystems.len(),
        12,
        "11 bundled + 1 user ecosystem expected"
    );
    let fake = rule_set
        .ecosystems
        .iter()
        .find(|ecosystem| ecosystem.ecosystem.id == "fake_ecosystem");
    assert!(
        fake.is_some(),
        "the user fixture must appear in the merged rule set"
    );
    assert_eq!(fake.unwrap().targets[0].id, "fake_target");
}

#[test]
fn bundled_only_repository_loads_all_11_shipped_ecosystems() {
    let repository = YamlRulesRepository::bundled_only();
    let rule_set = repository
        .load_rule_set()
        .expect("bundled rules must always load successfully");
    assert_eq!(rule_set.ecosystems.len(), 11);
}

#[test]
fn a_missing_user_directory_falls_back_to_bundled_only_without_error() {
    let repository = YamlRulesRepository::new(Some(PathBuf::from("does/not/exist")));
    let rule_set = repository
        .load_rule_set()
        .expect("a missing user dir must not fail the load");
    assert_eq!(rule_set.ecosystems.len(), 11);
}
