//! Chargement YAML des règles d'écosystème : fusion des 11 règles bundled (`embedded`) avec un
//! répertoire optionnel de règles utilisateur, validées structurellement (désérialisation `serde_yaml`)
//! et sémantiquement (champs non vides, identifiants au format attendu) contre les mêmes contraintes que
//! `rules/schema/ecosystem-rule.schema.json` (docs/05-moteur-regles.md §6).

use std::path::{Path, PathBuf};

use wg_domain::entities::RuleFile;
use wg_domain::errors::DomainError;
use wg_domain::ports::RulesRepositoryPort;
use wg_domain::rules::{EcosystemRule, RuleSet};
use wg_domain::services::rules_engine::is_valid_identifier;

use crate::heuristics_loader::{self, USER_HEURISTICS_FILE_NAME};
use crate::rule_merge;

/// Adaptateur `RulesRepositoryPort` : règles bundled + surcouche utilisateur optionnelle. `reload()`
/// relit systématiquement les deux sources depuis le disque — le rechargement à chaud est donc déjà
/// garanti par construction (`load_rule_set` ne met jamais en cache).
pub struct YamlRulesRepository {
    user_rules_dir: Option<PathBuf>,
}

impl YamlRulesRepository {
    /// `user_rules_dir` : répertoire de règles utilisateur (ex. résolu via `directories::ProjectDirs`
    /// par la composition root). `None`, ou un répertoire inexistant au moment du chargement, signifie
    /// "règles bundled uniquement" — jamais une erreur.
    pub fn new(user_rules_dir: Option<PathBuf>) -> Self {
        Self { user_rules_dir }
    }

    pub fn bundled_only() -> Self {
        Self::new(None)
    }
}

impl RulesRepositoryPort for YamlRulesRepository {
    fn load_rule_set(&self) -> Result<RuleSet, DomainError> {
        let bundled = crate::embedded::bundled_rules()?;
        let (user_ecosystems, user_heuristics_yaml) = match &self.user_rules_dir {
            Some(dir) => load_user_rules(dir)?,
            None => (Vec::new(), None),
        };
        let heuristics =
            heuristics_loader::load_heuristic_thresholds(user_heuristics_yaml.as_deref())?;

        Ok(RuleSet {
            ecosystems: rule_merge::merge(bundled, user_ecosystems),
            heuristics,
        })
    }

    fn reload(&self) -> Result<RuleSet, DomainError> {
        self.load_rule_set()
    }

    /// Docs/09-roadmap-v2.md Phase 13, docs/adr/0011 : vue fichier brute du répertoire de règles
    /// utilisateur, pour l'export de profil — jamais interprétée/validée ici, contrairement à
    /// `load_rule_set`. Un répertoire non résolu ou inexistant donne une liste vide, jamais une erreur
    /// (même tolérance que `load_rule_set`).
    fn export_user_rule_files(&self) -> Result<Vec<RuleFile>, DomainError> {
        let Some(dir) = &self.user_rules_dir else {
            return Ok(Vec::new());
        };
        if !dir.exists() {
            return Ok(Vec::new());
        }

        let entries = std::fs::read_dir(dir).map_err(|error| DomainError::Io {
            path: dir.to_path_buf(),
            message: error.to_string(),
        })?;

        let mut files = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| DomainError::Io {
                path: dir.to_path_buf(),
                message: error.to_string(),
            })?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("yaml") {
                continue;
            }
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let contents = std::fs::read_to_string(&path).map_err(|error| DomainError::Io {
                path: path.clone(),
                message: error.to_string(),
            })?;
            files.push(RuleFile {
                name: name.to_string(),
                contents,
            });
        }

        // Ordre déterministe : reproductibilité du hash d'intégrité (docs/adr/0011) et des tests, jamais
        // l'ordre arbitraire de `read_dir` (dépendant du filesystem/OS).
        files.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(files)
    }

    /// Écrit chaque fichier dans le répertoire de règles utilisateur, en écrasant un fichier de même nom
    /// (docs/adr/0011) — jamais de suppression des fichiers déjà présents qui ne font pas partie de
    /// `files` : l'import ajoute/remplace, ne purge jamais le répertoire cible.
    fn import_user_rule_files(&self, files: Vec<RuleFile>) -> Result<(), DomainError> {
        let Some(dir) = &self.user_rules_dir else {
            return Err(DomainError::Unexpected(
                "aucun répertoire de règles utilisateur résolu sur cette machine".to_string(),
            ));
        };

        std::fs::create_dir_all(dir).map_err(|error| DomainError::Io {
            path: dir.clone(),
            message: error.to_string(),
        })?;

        for file in files {
            let path = dir.join(&file.name);
            std::fs::write(&path, &file.contents).map_err(|error| DomainError::Io {
                path,
                message: error.to_string(),
            })?;
        }

        Ok(())
    }
}

/// Charge chaque `*.yaml` d'un répertoire utilisateur : les règles d'écosystème d'un côté, la surcouche
/// de seuils heuristiques (`heuristics.yaml`, nom réservé) de l'autre. Une règle individuellement
/// malformée est ignorée avec un avertissement — elle ne bloque jamais le chargement des autres règles
/// (docs/05-moteur-regles.md §6).
fn load_user_rules(dir: &Path) -> Result<(Vec<EcosystemRule>, Option<String>), DomainError> {
    if !dir.exists() {
        return Ok((Vec::new(), None));
    }

    let entries = std::fs::read_dir(dir).map_err(|error| DomainError::Io {
        path: dir.to_path_buf(),
        message: error.to_string(),
    })?;

    let mut rules = Vec::new();
    let mut heuristics_yaml = None;
    for entry in entries {
        let entry = entry.map_err(|error| DomainError::Io {
            path: dir.to_path_buf(),
            message: error.to_string(),
        })?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yaml") {
            continue;
        }

        if path.file_name().and_then(|name| name.to_str()) == Some(USER_HEURISTICS_FILE_NAME) {
            match std::fs::read_to_string(&path) {
                Ok(contents) => heuristics_yaml = Some(contents),
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "impossible de lire la surcouche de seuils heuristiques, ignorée");
                }
            }
            continue;
        }

        match std::fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|contents| parse_ecosystem_rule(&contents).map_err(|error| error.to_string()))
        {
            Ok(rule) => {
                if rule.targets.iter().any(|target| {
                    wg_domain::services::rules_engine::touches_denylisted_component(Path::new(
                        &target.pattern,
                    ))
                }) {
                    tracing::warn!(
                        path = %path.display(),
                        "règle utilisateur tentant de cibler un chemin du HARD_DENYLIST — cette cible \
                         précise sera silencieusement ignorée par le moteur de règles, jamais appliquée"
                    );
                }
                rules.push(rule);
            }
            Err(message) => {
                tracing::warn!(path = %path.display(), %message, "règle utilisateur invalide ignorée");
            }
        }
    }

    Ok((rules, heuristics_yaml))
}

/// Désérialise et valide une règle d'écosystème depuis une chaîne YAML. Séparée de la lecture disque
/// pour rester testable sans fichier temporaire.
pub fn parse_ecosystem_rule(yaml: &str) -> Result<EcosystemRule, DomainError> {
    let rule: EcosystemRule =
        serde_yaml::from_str(yaml).map_err(|error| DomainError::InvalidRule {
            message: error.to_string(),
        })?;
    validate(&rule)?;
    Ok(rule)
}

fn validate(rule: &EcosystemRule) -> Result<(), DomainError> {
    if !is_valid_identifier(&rule.ecosystem.id) {
        return Err(schema_error(format!(
            "ecosystem.id '{}' ne respecte pas le format ^[a-z][a-z0-9_]*$",
            rule.ecosystem.id
        )));
    }
    if rule.ecosystem.name.trim().is_empty() {
        return Err(schema_error(
            "ecosystem.name ne peut pas être vide".to_string(),
        ));
    }
    if rule.ecosystem.version < 1 {
        return Err(schema_error("ecosystem.version doit être >= 1".to_string()));
    }
    if rule.triggers.is_empty() {
        return Err(schema_error("au moins un trigger est requis".to_string()));
    }
    if rule.triggers.iter().any(|t| t.file.trim().is_empty()) {
        return Err(schema_error(
            "un trigger.file ne peut pas être vide".to_string(),
        ));
    }
    if rule.targets.is_empty() {
        return Err(schema_error("au moins une cible est requise".to_string()));
    }
    for target in &rule.targets {
        if !is_valid_identifier(&target.id) {
            return Err(schema_error(format!(
                "target.id '{}' ne respecte pas le format ^[a-z][a-z0-9_]*$",
                target.id
            )));
        }
        if target.pattern.trim().is_empty() {
            return Err(schema_error(format!(
                "target '{}' : pattern ne peut pas être vide",
                target.id
            )));
        }
        if target.description.trim().is_empty() {
            return Err(schema_error(format!(
                "target '{}' : description ne peut pas être vide",
                target.id
            )));
        }
    }
    Ok(())
}

fn schema_error(message: String) -> DomainError {
    DomainError::SchemaValidation { message }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_YAML: &str = r#"
ecosystem:
  id: fake_ecosystem
  name: "Fake Ecosystem (test)"
  version: 1
triggers:
  - file: fake.trigger
targets:
  - id: fake_target
    pattern: fake_target_dir
    kind: directory
    risk: safe
    category: build-cache
    description: "Cible factice pour test"
"#;

    #[test]
    fn parses_a_minimal_valid_rule() {
        let rule = parse_ecosystem_rule(VALID_YAML).expect("should parse");
        assert_eq!(rule.ecosystem.id, "fake_ecosystem");
        assert_eq!(rule.targets.len(), 1);
    }

    #[test]
    fn rejects_invalid_identifier_without_panicking() {
        let invalid = VALID_YAML.replace("fake_ecosystem", "FakeEcosystem");
        let result = parse_ecosystem_rule(&invalid);
        assert!(matches!(result, Err(DomainError::SchemaValidation { .. })));
    }

    #[test]
    fn rejects_missing_targets_without_panicking() {
        let malformed = r#"
ecosystem:
  id: fake_ecosystem
  name: "Fake"
  version: 1
triggers:
  - file: fake.trigger
targets: []
"#;
        let result = parse_ecosystem_rule(malformed);
        assert!(matches!(result, Err(DomainError::SchemaValidation { .. })));
    }

    #[test]
    fn rejects_malformed_yaml_without_panicking() {
        let result = parse_ecosystem_rule("not: [valid, yaml, structure");
        assert!(result.is_err());
    }

    #[test]
    fn export_user_rule_files_is_empty_without_a_user_directory() {
        let repository = YamlRulesRepository::bundled_only();
        assert!(repository.export_user_rule_files().unwrap().is_empty());
    }

    #[test]
    fn export_and_import_round_trip_the_same_yaml_files() {
        let source_dir = tempfile::tempdir().expect("source tempdir");
        std::fs::write(source_dir.path().join("custom.yaml"), VALID_YAML).unwrap();
        std::fs::write(
            source_dir.path().join(USER_HEURISTICS_FILE_NAME),
            "large_binary:\n  min_size_mb: 5\n",
        )
        .unwrap();
        // Non-yaml files in the directory must never be picked up.
        std::fs::write(source_dir.path().join("notes.txt"), "irrelevant").unwrap();

        let source = YamlRulesRepository::new(Some(source_dir.path().to_path_buf()));
        let files = source.export_user_rule_files().unwrap();

        assert_eq!(files.len(), 2, "only the two *.yaml files must be exported");
        assert!(files.iter().any(|f| f.name == "custom.yaml"));
        assert!(files.iter().any(|f| f.name == USER_HEURISTICS_FILE_NAME));

        let destination_dir = tempfile::tempdir().expect("destination tempdir");
        let destination = YamlRulesRepository::new(Some(destination_dir.path().to_path_buf()));
        destination.import_user_rule_files(files.clone()).unwrap();

        let reexported = destination.export_user_rule_files().unwrap();
        assert_eq!(
            reexported, files,
            "round-tripped files must be byte-identical"
        );

        // And the imported rule set must actually be loadable — not just present as files on disk.
        let rule_set = destination.load_rule_set().unwrap();
        assert!(rule_set
            .ecosystems
            .iter()
            .any(|rule| rule.ecosystem.id == "fake_ecosystem"));
    }

    #[test]
    fn import_never_deletes_a_pre_existing_file_not_part_of_the_import() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("pre_existing.yaml"), VALID_YAML).unwrap();

        let repository = YamlRulesRepository::new(Some(dir.path().to_path_buf()));
        repository
            .import_user_rule_files(vec![RuleFile {
                name: "new_one.yaml".to_string(),
                contents: VALID_YAML.replace("fake_ecosystem", "another_ecosystem"),
            }])
            .unwrap();

        let files = repository.export_user_rule_files().unwrap();
        assert_eq!(
            files.len(),
            2,
            "import must add/overwrite, never purge the directory"
        );
        assert!(files.iter().any(|f| f.name == "pre_existing.yaml"));
        assert!(files.iter().any(|f| f.name == "new_one.yaml"));
    }

    #[test]
    fn import_without_a_resolvable_user_directory_fails_clearly() {
        let repository = YamlRulesRepository::bundled_only();
        let result = repository.import_user_rule_files(vec![RuleFile {
            name: "x.yaml".to_string(),
            contents: String::new(),
        }]);
        assert!(result.is_err());
    }
}
