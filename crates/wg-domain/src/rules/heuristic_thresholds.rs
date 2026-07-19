use serde::{Deserialize, Serialize};

use crate::value_objects::FileSize;

/// Seuils configurables de la détection heuristique (docs/05-moteur-regles.md §7, `rules/heuristics/
/// default.yaml`). Chargés par `wg-infra-rules` (bundled + surcouche utilisateur) — modifier un seuil ne
/// nécessite jamais de recompilation (docs/06-roadmap.md, jalon Phase 3).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeuristicThresholds {
    pub large_binary_min_size: FileSize,
    pub old_log_min_age_days: u32,
    pub old_log_extensions: Vec<String>,
    pub archive_extensions: Vec<String>,
    pub video_extensions: Vec<String>,
    pub enable_magic_bytes_sniffing: bool,
    pub sql_dump_extensions: Vec<String>,
    pub sql_dump_content_sniff_bytes: usize,
    pub iso_extensions: Vec<String>,
    pub duplicate_detection: DuplicateDetectionConfig,
}

/// Seuils de la détection de doublons par contenu (Phase 11, docs/09-roadmap-v2.md, docs/adr/0010) :
/// contrairement aux autres détecteurs heuristiques (un seul fichier, un seul passage), le hash de
/// contenu exige de lire chaque fichier éligible dans son intégralité — coût qui croît avec la taille du
/// workspace, pas seulement son nombre d'entrées. `enabled: false` par défaut ("désactivé par défaut sur
/// les gros volumes, activable explicitement" — jalon Phase 11) : un scan classique ne paie jamais ce
/// coût tant que l'utilisateur ne l'active pas explicitement. `min_size_bytes` borne en plus le nombre de
/// fichiers effectivement hashés une fois activé, pour rester cohérent avec l'esprit des autres seuils
/// (`large_binary_min_size`) qui ciblent des fichiers "assez gros pour valoir la peine".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateDetectionConfig {
    pub enabled: bool,
    pub min_size_bytes: FileSize,
}

impl Default for DuplicateDetectionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            min_size_bytes: FileSize::bytes(50 * 1024 * 1024),
        }
    }
}

impl Default for HeuristicThresholds {
    fn default() -> Self {
        Self {
            large_binary_min_size: FileSize::bytes(200 * 1024 * 1024),
            old_log_min_age_days: 30,
            old_log_extensions: vec!["log".into(), "log.1".into(), "log.gz".into()],
            archive_extensions: vec![
                "zip".into(),
                "tar".into(),
                "tar.gz".into(),
                "tgz".into(),
                "7z".into(),
                "rar".into(),
                "xz".into(),
                "bz2".into(),
            ],
            video_extensions: vec![
                "mp4".into(),
                "mkv".into(),
                "avi".into(),
                "mov".into(),
                "webm".into(),
            ],
            enable_magic_bytes_sniffing: true,
            sql_dump_extensions: vec!["sql".into()],
            sql_dump_content_sniff_bytes: 4096,
            iso_extensions: vec!["iso".into()],
            duplicate_detection: DuplicateDetectionConfig::default(),
        }
    }
}
