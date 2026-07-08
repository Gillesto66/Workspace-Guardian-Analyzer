//! Règles bundled par défaut, embarquées dans le binaire au build (`include_str!`) — garantit un
//! fonctionnement complet sans aucune configuration dès la première installation
//! (docs/05-moteur-regles.md §6, docs/03-arborescence.md). Les 11 écosystèmes couverts nativement en v1
//! sont listés en docs/05-moteur-regles.md §8.

use wg_domain::errors::DomainError;
use wg_domain::rules::EcosystemRule;

use crate::yaml_loader::parse_ecosystem_rule;

const BUNDLED_YAML: &[&str] = &[
    include_str!("../../../rules/ecosystems/nodejs.yaml"),
    include_str!("../../../rules/ecosystems/rust.yaml"),
    include_str!("../../../rules/ecosystems/python.yaml"),
    include_str!("../../../rules/ecosystems/php.yaml"),
    include_str!("../../../rules/ecosystems/dart_flutter.yaml"),
    include_str!("../../../rules/ecosystems/go.yaml"),
    include_str!("../../../rules/ecosystems/java_maven.yaml"),
    include_str!("../../../rules/ecosystems/java_gradle.yaml"),
    include_str!("../../../rules/ecosystems/dotnet.yaml"),
    include_str!("../../../rules/ecosystems/ruby.yaml"),
    include_str!("../../../rules/ecosystems/cpp_cmake.yaml"),
];

/// Charge et valide les 11 règles bundled. Une règle bundled malformée serait un bug de notre propre
/// dépôt (pas une erreur utilisateur) : l'erreur est propagée plutôt que masquée, pour être détectée
/// immédiatement par `xtask validate-rules-schema`/la CI, jamais découverte silencieusement en
/// production.
pub fn bundled_rules() -> Result<Vec<EcosystemRule>, DomainError> {
    BUNDLED_YAML
        .iter()
        .map(|yaml| parse_ecosystem_rule(yaml))
        .collect()
}
