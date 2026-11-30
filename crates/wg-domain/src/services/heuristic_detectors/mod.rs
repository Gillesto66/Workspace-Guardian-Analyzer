//! Détection heuristique indépendante des écosystèmes (docs/05-moteur-regles.md §7,
//! docs/02-architecture.md §4.3) : exécutée sur les fichiers non prunés (hors zones déjà reconnues par
//! une règle d'écosystème). Combine extension (premier filtre, rapide) et sniffing de magic bytes pour
//! lever les ambiguïtés (ex. un `.iso` renommé `.txt`, un `.log` qui est en réalité une base SQLite).
//!
//! Logique pure : un détecteur ne fait jamais d'I/O lui-même (`sample` est déjà lu par l'infrastructure
//! via `FileSystemPort::read_sample`) — testable unitairement sans fichier temporaire.

mod archive;
mod iso_image;
mod large_binary;
mod log_file;
mod sql_dump;
mod sqlite;
mod video;

use crate::entities::{CleanupCategory, EntryInfo};
use crate::rules::HeuristicThresholds;
use crate::value_objects::{Confidence, RiskLevel};

#[derive(Debug, Clone, PartialEq)]
pub struct HeuristicMatch {
    pub matched_signal: String,
    pub category: CleanupCategory,
    pub risk: RiskLevel,
    pub confidence: Confidence,
    pub description: String,
}

pub trait HeuristicDetector: Send + Sync {
    fn id(&self) -> &'static str;

    /// Reçoit uniquement les métadonnées + un échantillon d'octets optionnel déjà lu par l'infra (le
    /// domaine ne fait jamais d'I/O lui-même — l'échantillon transite par `FileSystemPort`).
    fn detect(
        &self,
        entry: &EntryInfo,
        sample: Option<&[u8]>,
        thresholds: &HeuristicThresholds,
    ) -> Option<HeuristicMatch>;
}

/// Registre construit une fois au démarrage (compromis assumé, docs/05-moteur-regles.md §7) : les
/// détecteurs magic-bytes-confirmés (`sqlite`, `iso_image`) sont essayés en premier — une confirmation
/// par signature l'emporte sur un simple indice d'extension pour le même fichier.
pub fn default_registry() -> Vec<Box<dyn HeuristicDetector>> {
    vec![
        Box::new(sqlite::SqliteDetector),
        Box::new(iso_image::IsoImageDetector),
        Box::new(sql_dump::SqlDumpDetector),
        Box::new(archive::ArchiveDetector),
        Box::new(video::VideoDetector),
        Box::new(log_file::OldLogDetector),
        Box::new(large_binary::LargeBinaryDetector),
    ]
}

/// Calcule, sans I/O, la taille d'échantillon nécessaire pour que le registre puisse statuer sur un
/// fichier donné : 0 si le sniffing magic-bytes est désactivé, si le fichier n'est candidat à aucun
/// détecteur par son extension ou sa taille ([`is_heuristic_candidate`]), ou s'il est vide ; sinon le
/// maximum requis par les détecteurs concernés — une seule lecture par fichier, jamais une par détecteur.
///
/// Pourquoi la lecture est paresseuse (docs/adr/0018) : ouvrir un fichier coûte 8 à 20 ms sous Windows
/// (antivirus à l'ouverture), soit des minutes sur un workspace de quelques dizaines de milliers de
/// fichiers, alors que lister ces mêmes fichiers prend une seconde. La signature ne sert qu'à corriger la
/// classification d'un fichier déjà proposé par extension ou taille (ex. un `.log` qui est en réalité une
/// base SQLite ne doit jamais être proposé comme log ancien) : un fichier qu'aucun détecteur ne retient
/// n'est jamais ouvert.
pub fn required_sample_size(entry: &EntryInfo, thresholds: &HeuristicThresholds) -> usize {
    if !thresholds.enable_magic_bytes_sniffing || !is_heuristic_candidate(entry, thresholds) {
        return 0;
    }

    let mut needed = sqlite::SIGNATURE.len();

    if matches_any_extension(&entry.name, &thresholds.sql_dump_extensions).is_some() {
        needed = needed.max(thresholds.sql_dump_content_sniff_bytes);
    }

    let large_enough_for_iso =
        entry.size.0 as usize >= iso_image::SIGNATURE_OFFSET + iso_image::SIGNATURE.len();
    if matches_any_extension(&entry.name, &thresholds.iso_extensions).is_some()
        || large_enough_for_iso
    {
        needed = needed.max(iso_image::SIGNATURE_OFFSET + iso_image::SIGNATURE.len());
    }

    needed.min(entry.size.0 as usize)
}

/// Vrai si au moins un détecteur peut retenir ce fichier sans en lire le contenu : extension de log,
/// d'archive, de vidéo, de dump SQL ou d'image ISO, ou taille de « gros binaire ». Seuls ces fichiers
/// justifient la lecture d'un échantillon (voir [`required_sample_size`]).
pub fn is_heuristic_candidate(entry: &EntryInfo, thresholds: &HeuristicThresholds) -> bool {
    let extension_lists = [
        &thresholds.old_log_extensions,
        &thresholds.archive_extensions,
        &thresholds.video_extensions,
        &thresholds.sql_dump_extensions,
        &thresholds.iso_extensions,
    ];
    entry.size >= thresholds.large_binary_min_size
        || extension_lists
            .iter()
            .any(|extensions| matches_any_extension(&entry.name, extensions).is_some())
}

/// Vrai si `name` se termine par `.{ext}` pour l'un des `extensions` (insensible à la casse) — couvre
/// aussi bien une extension simple (`.zip`) qu'une extension composée (`.tar.gz`).
///
/// Sans allocation : appelée pour chaque fichier du scan, une version qui construisait des chaînes en
/// minuscules allouait une quarantaine de fois par fichier.
pub(crate) fn matches_any_extension<'a>(name: &str, extensions: &'a [String]) -> Option<&'a str> {
    extensions
        .iter()
        .find(|extension| has_extension(name, extension))
        .map(|extension| extension.as_str())
}

fn has_extension(name: &str, extension: &str) -> bool {
    let name = name.as_bytes();
    let extension = extension.as_bytes();
    let Some(dot_index) = name.len().checked_sub(extension.len() + 1) else {
        return false;
    };
    name[dot_index] == b'.' && name[dot_index + 1..].eq_ignore_ascii_case(extension)
}

/// Exécute un registre de détecteurs sur une entrée et retourne la première correspondance (l'ordre du
/// registre encode la priorité — confirmation par signature avant simple indice d'extension/taille).
/// Logique partagée par tous les adaptateurs `FileSystemPort` pour rester cohérente entre
/// `RealFileSystem` et `InMemoryFileSystem` (ADR 0005) : un seul point d'implémentation de la règle
/// "premier match gagne", jamais dupliqué côté infrastructure.
pub fn detect_first_match(
    registry: &[Box<dyn HeuristicDetector>],
    entry: &EntryInfo,
    sample: Option<&[u8]>,
    thresholds: &HeuristicThresholds,
) -> Option<(&'static str, HeuristicMatch)> {
    registry.iter().find_map(|detector| {
        detector
            .detect(entry, sample, thresholds)
            .map(|found| (detector.id(), found))
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::entities::EntryKind;
    use crate::value_objects::FileSize;

    fn file_entry(name: &str, size_bytes: u64, age_days: u64) -> EntryInfo {
        EntryInfo {
            name: name.to_string(),
            path: PathBuf::from(name),
            kind: EntryKind::File,
            size: FileSize::bytes(size_bytes),
            modified: SystemTime::now() - Duration::from_secs(age_days * 86_400),
        }
    }

    fn detect(entry: &EntryInfo, sample: Option<&[u8]>) -> Option<(&'static str, HeuristicMatch)> {
        detect_first_match(
            &default_registry(),
            entry,
            sample,
            &HeuristicThresholds::default(),
        )
    }

    // --- archive ---

    #[test]
    fn archive_true_positive() {
        let entry = file_entry("backup.zip", 1024, 0);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), Some("archive"));
    }

    #[test]
    fn archive_compound_extension_true_positive() {
        let entry = file_entry("backup.tar.gz", 1024, 0);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), Some("archive"));
    }

    #[test]
    fn archive_true_negative() {
        let entry = file_entry("readme.md", 1024, 0);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), None);
    }

    // --- video ---

    #[test]
    fn video_true_positive() {
        let entry = file_entry("demo.mp4", 1024, 0);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), Some("video"));
    }

    // --- old_log ---

    #[test]
    fn old_log_true_positive_when_extension_and_age_match() {
        let entry = file_entry("server.log", 1024, 45);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), Some("old_log"));
    }

    #[test]
    fn old_log_true_negative_when_too_recent() {
        let entry = file_entry("server.log", 1024, 2);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), None);
    }

    #[test]
    fn old_log_true_negative_wrong_extension() {
        let entry = file_entry("server.txt", 1024, 45);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), None);
    }

    // --- sqlite ---

    #[test]
    fn sqlite_true_positive_regardless_of_extension() {
        let mut sample = sqlite::SIGNATURE.to_vec();
        sample.extend_from_slice(&[0u8; 100]);
        // Piège explicite (docs/06-roadmap.md Phase 3) : un ".log" qui est en réalité une base SQLite.
        let entry = file_entry("server.log", sample.len() as u64, 45);
        assert_eq!(
            detect(&entry, Some(&sample)).map(|(id, _)| id),
            Some("sqlite")
        );
    }

    #[test]
    fn sqlite_true_negative_on_random_bytes() {
        let sample = vec![0u8; 32];
        let entry = file_entry("data.bin", sample.len() as u64, 0);
        assert_eq!(detect(&entry, Some(&sample)).map(|(id, _)| id), None);
    }

    // --- sql_dump ---

    #[test]
    fn sql_dump_true_positive_extension_and_content() {
        let sample = b"-- dump\nCREATE TABLE users (id INT);\n".to_vec();
        let entry = file_entry("backup.sql", sample.len() as u64, 0);
        assert_eq!(
            detect(&entry, Some(&sample)).map(|(id, _)| id),
            Some("sql_dump")
        );
    }

    #[test]
    fn sql_dump_true_negative_wrong_extension_even_with_matching_content() {
        let sample = b"CREATE TABLE users (id INT);".to_vec();
        let entry = file_entry("notes.txt", sample.len() as u64, 0);
        assert_eq!(detect(&entry, Some(&sample)).map(|(id, _)| id), None);
    }

    #[test]
    fn sql_dump_true_negative_right_extension_no_matching_content() {
        let sample = b"SELECT * FROM users;".to_vec();
        let entry = file_entry("query.sql", sample.len() as u64, 0);
        assert_eq!(detect(&entry, Some(&sample)).map(|(id, _)| id), None);
    }

    // --- iso_image ---

    #[test]
    fn iso_image_true_positive_via_magic_bytes_disguised_as_txt() {
        let mut sample = vec![0u8; iso_image::SIGNATURE_OFFSET];
        sample.extend_from_slice(iso_image::SIGNATURE);
        // Piège explicite (docs/06-roadmap.md Phase 3) : un ".iso" renommé ".txt".
        let entry = file_entry("definitely_not_an_iso.txt", sample.len() as u64, 0);
        assert_eq!(
            detect(&entry, Some(&sample)).map(|(id, _)| id),
            Some("iso_image")
        );
    }

    #[test]
    fn iso_image_true_positive_via_extension_when_sample_too_short() {
        let entry = file_entry("disk.iso", 10, 0);
        assert_eq!(
            detect(&entry, Some(&[0u8; 10])).map(|(id, _)| id),
            Some("iso_image")
        );
    }

    #[test]
    fn iso_image_true_negative() {
        let entry = file_entry("disk.dat", 1024, 0);
        assert_eq!(detect(&entry, Some(&[0u8; 1024])).map(|(id, _)| id), None);
    }

    // --- large_binary ---

    #[test]
    fn large_binary_true_positive_above_threshold() {
        let threshold = HeuristicThresholds::default().large_binary_min_size.0;
        let entry = file_entry("blob.dat", threshold + 1, 0);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), Some("large_binary"));
    }

    #[test]
    fn large_binary_true_negative_below_threshold() {
        let threshold = HeuristicThresholds::default().large_binary_min_size.0;
        let entry = file_entry("small.dat", threshold - 1, 0);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), None);
    }

    #[test]
    fn large_binary_boundary_exactly_at_threshold_is_positive() {
        let threshold = HeuristicThresholds::default().large_binary_min_size.0;
        let entry = file_entry("exact.dat", threshold, 0);
        assert_eq!(detect(&entry, None).map(|(id, _)| id), Some("large_binary"));
    }

    // --- required_sample_size ---

    #[test]
    fn required_sample_size_is_zero_when_sniffing_disabled() {
        let thresholds = HeuristicThresholds {
            enable_magic_bytes_sniffing: false,
            ..Default::default()
        };
        let entry = file_entry("disk.iso", 1_000_000, 0);
        assert_eq!(required_sample_size(&entry, &thresholds), 0);
    }

    #[test]
    fn required_sample_size_covers_iso_offset_for_large_files() {
        let entry = file_entry("mystery.bin", 300 * 1024 * 1024, 0);
        let needed = required_sample_size(&entry, &HeuristicThresholds::default());
        assert!(needed >= iso_image::SIGNATURE_OFFSET + iso_image::SIGNATURE.len());
    }

    #[test]
    fn required_sample_size_stays_small_for_small_files() {
        let entry = file_entry("tiny.log", 10, 0);
        assert_eq!(
            required_sample_size(&entry, &HeuristicThresholds::default()),
            10
        );
    }

    #[test]
    fn required_sample_size_is_zero_for_files_no_detector_retains() {
        let thresholds = HeuristicThresholds::default();
        for entry in [
            file_entry("texture.bin", 1_000_000, 0),
            file_entry("notes.txt", 50_000, 400),
            file_entry("app.db", 4096, 0),
        ] {
            assert_eq!(
                required_sample_size(&entry, &thresholds),
                0,
                "{}",
                entry.name
            );
        }
    }

    #[test]
    fn extension_matching_is_case_insensitive_and_requires_the_dot() {
        let extensions = vec!["zip".to_string(), "tar.gz".to_string()];
        assert_eq!(
            matches_any_extension("Backup.ZIP", &extensions),
            Some("zip")
        );
        assert_eq!(
            matches_any_extension("site.TAR.gz", &extensions),
            Some("tar.gz")
        );
        assert_eq!(matches_any_extension(".zip", &extensions), Some("zip"));
        assert_eq!(matches_any_extension("zip", &extensions), None);
        assert_eq!(matches_any_extension("archivezip", &extensions), None);
        assert_eq!(matches_any_extension("é.zip", &extensions), Some("zip"));
    }

    #[test]
    fn heuristic_candidates_cover_extensions_and_large_size() {
        let thresholds = HeuristicThresholds::default();
        assert!(is_heuristic_candidate(
            &file_entry("server.log", 10, 0),
            &thresholds
        ));
        assert!(is_heuristic_candidate(
            &file_entry("dump.SQL", 10, 0),
            &thresholds
        ));
        assert!(is_heuristic_candidate(
            &file_entry("backup.tar.gz", 10, 0),
            &thresholds
        ));
        assert!(is_heuristic_candidate(
            &file_entry("blob", 200 * 1024 * 1024, 0),
            &thresholds
        ));
        assert!(!is_heuristic_candidate(
            &file_entry("main.rs", 10, 0),
            &thresholds
        ));
    }
}
