//! Manifeste compagnon d'un plugin (`<nom>.json` à côté de `<nom>.wasm`) : identité minimale affichée à
//! l'utilisateur avant toute activation (docs/adr/0009). Un `.wasm` sans manifeste valide est ignoré avec
//! un avertissement, jamais chargé sous un identifiant deviné.

use serde::Deserialize;

use wg_domain::errors::DomainError;
use wg_domain::ports::PluginDescriptor;
use wg_domain::services::rules_engine::is_valid_identifier;

#[derive(Debug, Deserialize)]
struct ManifestFile {
    id: String,
    name: String,
    version: String,
}

/// Désérialise et valide un manifeste de plugin. `verified` n'est jamais lu depuis le fichier : aucune
/// infrastructure de signature n'existe encore (docs/adr/0009, "Provenance des plugins") — un plugin est
/// donc toujours considéré non vérifié, quel que soit le contenu du manifeste.
pub fn parse_manifest(json: &str) -> Result<PluginDescriptor, DomainError> {
    let manifest: ManifestFile =
        serde_json::from_str(json).map_err(|error| DomainError::InvalidRule {
            message: format!("manifeste de plugin invalide : {error}"),
        })?;

    if !is_valid_identifier(&manifest.id) {
        return Err(DomainError::SchemaValidation {
            message: format!(
                "plugin.id '{}' ne respecte pas le format ^[a-z][a-z0-9_]*$",
                manifest.id
            ),
        });
    }
    if manifest.name.trim().is_empty() {
        return Err(DomainError::SchemaValidation {
            message: "plugin.name ne peut pas être vide".to_string(),
        });
    }
    if manifest.version.trim().is_empty() {
        return Err(DomainError::SchemaValidation {
            message: "plugin.version ne peut pas être vide".to_string(),
        });
    }

    Ok(PluginDescriptor {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        verified: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_minimal_valid_manifest() {
        let descriptor = parse_manifest(
            r#"{"id": "monorepo_demo", "name": "Monorepo Demo", "version": "0.1.0"}"#,
        )
        .expect("should parse");

        assert_eq!(descriptor.id, "monorepo_demo");
        assert!(!descriptor.verified);
    }

    #[test]
    fn rejects_invalid_identifier_without_panicking() {
        let result = parse_manifest(r#"{"id": "Monorepo-Demo", "name": "x", "version": "0.1.0"}"#);
        assert!(matches!(result, Err(DomainError::SchemaValidation { .. })));
    }

    #[test]
    fn rejects_empty_name_without_panicking() {
        let result = parse_manifest(r#"{"id": "demo", "name": "  ", "version": "0.1.0"}"#);
        assert!(matches!(result, Err(DomainError::SchemaValidation { .. })));
    }

    #[test]
    fn rejects_malformed_json_without_panicking() {
        let result = parse_manifest("not json");
        assert!(result.is_err());
    }
}
