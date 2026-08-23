//! Moteur de règles Custom Cleanup (V3, docs/adr/0016). Logique pure : ne fait jamais d'I/O, consomme
//! uniquement des `EntryInfo` déjà lus par l'infrastructure — même principe que `rules_engine`.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::entities::{CustomRule, EntryInfo, EntryKind};

const SECONDS_PER_DAY: u64 = 86_400;

/// Vrai si `entry` satisfait **toutes** les conditions renseignées par `rule` (combinaison ET, mission V3
/// §2.C) — un champ non renseigné n'est jamais un filtre. Ne matche jamais un répertoire ou un lien
/// symbolique : Custom Cleanup cible des fichiers individuels dans ce premier périmètre (docs/11-roadmap-v3.md
/// Phase 7), jamais un agrégat de dossier qui masquerait la preuve individuelle de chaque fichier.
pub fn matches(entry: &EntryInfo, rule: &CustomRule, now: SystemTime) -> bool {
    if entry.kind != EntryKind::File {
        return false;
    }

    if !rule.extensions.is_empty() {
        let lower_name = entry.name.to_ascii_lowercase();
        let has_matching_extension = rule
            .extensions
            .iter()
            .any(|extension| lower_name.ends_with(&format!(".{}", extension.to_ascii_lowercase())));
        if !has_matching_extension {
            return false;
        }
    }

    if let Some(min_size_bytes) = rule.min_size_bytes {
        if entry.size.0 < min_size_bytes {
            return false;
        }
    }

    if let Some(min_age_days) = rule.min_age_days {
        let min_age = Duration::from_secs(u64::from(min_age_days) * SECONDS_PER_DAY);
        let age = now.duration_since(entry.modified).unwrap_or(Duration::ZERO);
        if age < min_age {
            return false;
        }
    }

    true
}

/// Racines système protégées, jamais autorisées comme `CustomRule.locations` (mission V3 §10 : "ne jamais
/// permettre silencieusement une règle capable de cibler l'ensemble du système"). Volontairement une liste
/// fermée et explicite par OS plutôt qu'une heuristique — une liste peut être revue et complétée, une
/// heuristique de "chemin qui semble système" ne peut pas être auditée avec la même confiance. Fonction
/// pure et déterministe à dessein (aucune lecture de variable d'environnement ici) : le domaine ne touche
/// jamais le monde extérieur (docs/02-architecture.md §4.6), même pour une simple variable d'environnement
/// — voir `is_system_critical_path` pour la protection du dossier utilisateur, qui reçoit cette
/// information en paramètre plutôt que de la lire elle-même.
#[cfg(target_os = "windows")]
fn system_critical_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from(r"C:\Windows"),
        PathBuf::from(r"C:\Program Files"),
        PathBuf::from(r"C:\Program Files (x86)"),
        PathBuf::from(r"C:\ProgramData"),
    ]
}

#[cfg(not(target_os = "windows"))]
fn system_critical_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/"),
        PathBuf::from("/etc"),
        PathBuf::from("/usr"),
        PathBuf::from("/bin"),
        PathBuf::from("/sbin"),
        PathBuf::from("/lib"),
        PathBuf::from("/lib64"),
        PathBuf::from("/boot"),
        PathBuf::from("/sys"),
        PathBuf::from("/proc"),
        PathBuf::from("/System"),
        PathBuf::from("/Library"),
        PathBuf::from("/Applications"),
    ]
}

/// Vrai si `path` est exactement une racine système critique (jamais un simple "contient", qui
/// interdirait aussi des sous-dossiers légitimes comme `C:\Windows\Temp` — hors périmètre de cette
/// protection de premier niveau, docs/11-roadmap-v3.md Phase 7), une racine de lecteur/le système de
/// fichiers racine lui-même, ou (si fourni) la racine du dossier utilisateur courant. `home_dir` est
/// injecté par l'appelant (résolu via `directories` côté application/infrastructure) plutôt que lu
/// directement ici — cette fonction reste pure et déterministe, testable sans dépendre de l'environnement
/// du poste qui exécute les tests.
pub fn is_system_critical_path(path: &Path, home_dir: Option<&Path>) -> bool {
    if path.parent().is_none() {
        // Racine de lecteur (`C:\`) ou racine `/` — toujours protégée, quelle que soit la plateforme de
        // compilation (une règle synchronisée depuis un autre OS ne doit jamais être appliquée en aveugle).
        return true;
    }

    if let Some(home_dir) = home_dir {
        if paths_equal_ignoring_trailing_separator(path, home_dir) {
            return true;
        }
    }

    system_critical_roots()
        .iter()
        .any(|critical| paths_equal_ignoring_trailing_separator(path, critical))
}

fn paths_equal_ignoring_trailing_separator(a: &Path, b: &Path) -> bool {
    let normalize = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_ascii_lowercase()
    };
    normalize(a) == normalize(b)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::value_objects::FileSize;

    fn file_entry(name: &str, size_bytes: u64, age_days: u64) -> EntryInfo {
        EntryInfo {
            name: name.to_string(),
            path: PathBuf::from(name),
            kind: EntryKind::File,
            size: FileSize::bytes(size_bytes),
            modified: SystemTime::now() - Duration::from_secs(age_days * SECONDS_PER_DAY),
        }
    }

    fn rule(
        extensions: &[&str],
        min_size_bytes: Option<u64>,
        min_age_days: Option<u32>,
    ) -> CustomRule {
        CustomRule {
            id: "rule-1".to_string(),
            name: "test rule".to_string(),
            extensions: extensions.iter().map(|s| s.to_string()).collect(),
            min_size_bytes,
            min_age_days,
            locations: vec![PathBuf::from("/workspace")],
        }
    }

    #[test]
    fn an_empty_rule_matches_any_file() {
        let entry = file_entry("anything.bin", 1, 0);
        assert!(matches(&entry, &rule(&[], None, None), SystemTime::now()));
    }

    #[test]
    fn a_directory_never_matches_even_if_conditions_would_otherwise_pass() {
        let entry = EntryInfo {
            name: "big-folder".to_string(),
            path: PathBuf::from("big-folder"),
            kind: EntryKind::Directory,
            size: FileSize::bytes(1_000_000_000),
            modified: SystemTime::now(),
        };
        assert!(!matches(&entry, &rule(&[], None, None), SystemTime::now()));
    }

    #[test]
    fn extension_size_and_age_all_combine_with_and() {
        let matching_rule = rule(&["log"], Some(1_000), Some(30));

        let all_conditions_met = file_entry("server.log", 2_000, 60);
        assert!(matches(
            &all_conditions_met,
            &matching_rule,
            SystemTime::now()
        ));

        let wrong_extension = file_entry("server.txt", 2_000, 60);
        assert!(!matches(
            &wrong_extension,
            &matching_rule,
            SystemTime::now()
        ));

        let too_small = file_entry("server.log", 500, 60);
        assert!(!matches(&too_small, &matching_rule, SystemTime::now()));

        let too_recent = file_entry("server.log", 2_000, 5);
        assert!(!matches(&too_recent, &matching_rule, SystemTime::now()));
    }

    #[test]
    fn extension_matching_is_case_insensitive() {
        let entry = file_entry("SERVER.LOG", 1, 0);
        assert!(matches(
            &entry,
            &rule(&["log"], None, None),
            SystemTime::now()
        ));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_drive_root_is_always_critical() {
        assert!(is_system_critical_path(Path::new(r"C:\"), None));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_directory_is_critical_but_a_sibling_user_folder_is_not() {
        assert!(is_system_critical_path(Path::new(r"C:\Windows"), None));
        assert!(!is_system_critical_path(
            Path::new(r"C:\Users\someone\Documents\my-project"),
            None
        ));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn the_filesystem_root_is_always_critical() {
        assert!(is_system_critical_path(Path::new("/"), None));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn etc_is_critical_but_a_project_directory_is_not() {
        assert!(is_system_critical_path(Path::new("/etc"), None));
        assert!(!is_system_critical_path(
            Path::new("/home/someone/project"),
            None
        ));
    }

    #[test]
    fn the_users_home_directory_itself_is_critical_when_provided() {
        let home = Path::new("/home/someone");
        assert!(is_system_critical_path(home, Some(home)));
        assert!(!is_system_critical_path(
            Path::new("/home/someone/project"),
            Some(home)
        ));
    }

    #[test]
    fn without_a_home_dir_only_the_fixed_list_and_drive_roots_are_critical() {
        assert!(!is_system_critical_path(Path::new("/home/someone"), None));
    }
}
