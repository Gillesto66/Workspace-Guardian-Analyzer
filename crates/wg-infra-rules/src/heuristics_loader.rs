//! Chargement des seuils heuristiques (docs/05-moteur-regles.md §7, `rules/heuristics/default.yaml`).
//!
//! Contrairement aux règles d'écosystème (une par fichier, fusionnées par id), les seuils heuristiques
//! forment un unique jeu de valeurs : la surcouche utilisateur (`heuristics.yaml` dans le répertoire de
//! configuration) ne remplace que les champs qu'elle spécifie explicitement, les autres restent aux
//! valeurs par défaut — c'est pourquoi tous les champs de [`RawHeuristics`] sont optionnels.

use serde::Deserialize;

use wg_domain::errors::DomainError;
use wg_domain::rules::HeuristicThresholds;
use wg_domain::value_objects::FileSize;

const BUNDLED_HEURISTICS_YAML: &str = include_str!("../../../rules/heuristics/default.yaml");

/// Nom réservé, en dehors de l'espace des ids d'écosystème (`^[a-z][a-z0-9_]*$` interdit le point) :
/// distingue sans ambiguïté un fichier de seuils heuristiques d'une règle d'écosystème dans le même
/// répertoire utilisateur.
pub const USER_HEURISTICS_FILE_NAME: &str = "heuristics.yaml";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHeuristics {
    large_binary: Option<RawLargeBinary>,
    old_log: Option<RawOldLog>,
    archive: Option<RawExtensions>,
    video: Option<RawExtensions>,
    sqlite: Option<RawMagicBytesOnly>,
    sql_dump: Option<RawSqlDump>,
    iso_image: Option<RawIsoImage>,
    duplicate_detection: Option<RawDuplicateDetection>,
}

#[derive(Debug, Deserialize)]
struct RawLargeBinary {
    min_size_mb: u64,
}

#[derive(Debug, Deserialize)]
struct RawOldLog {
    min_age_days: Option<u32>,
    extensions: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct RawExtensions {
    extensions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawMagicBytesOnly {
    enable_magic_bytes: bool,
}

#[derive(Debug, Deserialize)]
struct RawSqlDump {
    extensions: Option<Vec<String>>,
    content_sniff_bytes: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct RawIsoImage {
    extensions: Option<Vec<String>>,
    enable_magic_bytes: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct RawDuplicateDetection {
    enabled: Option<bool>,
    min_size_mb: Option<u64>,
}

/// Charge `rules/heuristics/default.yaml` (bundled) comme base, en écrasant chaque valeur avec la
/// surcouche utilisateur si un fichier `heuristics.yaml` est fourni.
pub fn load_heuristic_thresholds(
    user_raw: Option<&str>,
) -> Result<HeuristicThresholds, DomainError> {
    let mut thresholds = HeuristicThresholds::default();
    apply(&mut thresholds, parse(BUNDLED_HEURISTICS_YAML)?);
    if let Some(user_yaml) = user_raw {
        apply(&mut thresholds, parse(user_yaml)?);
    }
    Ok(thresholds)
}

fn parse(yaml: &str) -> Result<RawHeuristics, DomainError> {
    serde_yaml::from_str(yaml).map_err(|error| DomainError::InvalidRule {
        message: error.to_string(),
    })
}

fn apply(thresholds: &mut HeuristicThresholds, raw: RawHeuristics) {
    if let Some(large_binary) = raw.large_binary {
        thresholds.large_binary_min_size = FileSize::bytes(large_binary.min_size_mb * 1024 * 1024);
    }
    if let Some(old_log) = raw.old_log {
        if let Some(min_age_days) = old_log.min_age_days {
            thresholds.old_log_min_age_days = min_age_days;
        }
        if let Some(extensions) = old_log.extensions {
            thresholds.old_log_extensions = extensions;
        }
    }
    if let Some(archive) = raw.archive {
        thresholds.archive_extensions = archive.extensions;
    }
    if let Some(video) = raw.video {
        thresholds.video_extensions = video.extensions;
    }
    if let Some(sqlite) = raw.sqlite {
        thresholds.enable_magic_bytes_sniffing = sqlite.enable_magic_bytes;
    }
    if let Some(sql_dump) = raw.sql_dump {
        if let Some(extensions) = sql_dump.extensions {
            thresholds.sql_dump_extensions = extensions;
        }
        if let Some(content_sniff_bytes) = sql_dump.content_sniff_bytes {
            thresholds.sql_dump_content_sniff_bytes = content_sniff_bytes;
        }
    }
    if let Some(iso_image) = raw.iso_image {
        if let Some(extensions) = iso_image.extensions {
            thresholds.iso_extensions = extensions;
        }
        // `sqlite.enable_magic_bytes` et `iso_image.enable_magic_bytes` partagent un seul indicateur côté
        // domaine (`HeuristicThresholds::enable_magic_bytes_sniffing`) — pas de raison produit de vouloir
        // activer le sniffing pour l'un et pas l'autre ; la dernière section lue l'emporte si les deux
        // sont spécifiées avec des valeurs différentes.
        if let Some(enable_magic_bytes) = iso_image.enable_magic_bytes {
            thresholds.enable_magic_bytes_sniffing = enable_magic_bytes;
        }
    }
    if let Some(duplicate_detection) = raw.duplicate_detection {
        if let Some(enabled) = duplicate_detection.enabled {
            thresholds.duplicate_detection.enabled = enabled;
        }
        if let Some(min_size_mb) = duplicate_detection.min_size_mb {
            thresholds.duplicate_detection.min_size_bytes =
                FileSize::bytes(min_size_mb * 1024 * 1024);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_defaults_load_successfully() {
        let thresholds = load_heuristic_thresholds(None).expect("bundled heuristics must load");
        assert_eq!(
            thresholds.large_binary_min_size,
            FileSize::bytes(200 * 1024 * 1024)
        );
        assert_eq!(thresholds.old_log_min_age_days, 30);
        assert!(thresholds.enable_magic_bytes_sniffing);
        // Désactivée par défaut (Phase 11, jalon "désactivé par défaut sur les gros volumes") : un scan
        // classique ne doit jamais payer le coût du hash de contenu sans opt-in explicite.
        assert!(!thresholds.duplicate_detection.enabled);
    }

    #[test]
    fn duplicate_detection_can_be_enabled_and_tuned_via_user_override() {
        let user_yaml = "duplicate_detection:\n  enabled: true\n  min_size_mb: 10\n";
        let thresholds = load_heuristic_thresholds(Some(user_yaml)).expect("override must apply");

        assert!(thresholds.duplicate_detection.enabled);
        assert_eq!(
            thresholds.duplicate_detection.min_size_bytes,
            FileSize::bytes(10 * 1024 * 1024)
        );
    }

    #[test]
    fn user_override_changes_only_the_specified_field() {
        let user_yaml = "large_binary:\n  min_size_mb: 5\n";
        let thresholds = load_heuristic_thresholds(Some(user_yaml)).expect("override must apply");

        assert_eq!(
            thresholds.large_binary_min_size,
            FileSize::bytes(5 * 1024 * 1024)
        );
        // Les autres seuils restent aux valeurs bundled, non écrasées par l'override partiel.
        assert_eq!(thresholds.old_log_min_age_days, 30);
        assert_eq!(
            thresholds.archive_extensions,
            HeuristicThresholds::default().archive_extensions
        );
    }

    #[test]
    fn malformed_user_override_is_reported_as_a_domain_error() {
        let result = load_heuristic_thresholds(Some("not: [valid"));
        assert!(result.is_err());
    }
}
