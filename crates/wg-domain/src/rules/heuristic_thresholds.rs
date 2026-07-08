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
        }
    }
}
