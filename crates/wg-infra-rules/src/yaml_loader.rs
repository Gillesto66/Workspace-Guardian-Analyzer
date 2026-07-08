//! Chargement YAML des règles d'écosystème : fusion des 11 règles bundled (`embedded`) avec un
//! répertoire optionnel de règles utilisateur, validées structurellement (désérialisation `serde_yaml`)
//! et sémantiquement (champs non vides, identifiants au format attendu) contre les mêmes contraintes que
//! `rules/schema/ecosystem-rule.schema.json` (docs/05-moteur-regles.md §6).

use std::path::{Path, PathBuf};

use wg_domain::errors::DomainError;
use wg_domain::ports::RulesRepositoryPort;
use wg_domain::rules::{EcosystemRule, RuleSet};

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

fn is_valid_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        }
        _ => false,
    }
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
}
