//! Windows uniquement pour cette première catégorie de preuve (docs/11-roadmap-v3.md Phase 6, mission V3
//! §9) : dossiers de premier niveau sous `%LOCALAPPDATA%`/`%APPDATA%`, croisés en domaine
//! (`services::system_residues::cross_reference`) contre les applications recensées dans les ruches
//! `Uninstall` standard. Lecture seule de la base de registre, jamais d'écriture.
//!
//! **Non vérifié par compilation dans cet environnement** (pas d'accès à un registre Windows réel ni à un
//! toolchain `x86_64-pc-windows-msvc` ici) — à valider par `cargo check`/`cargo test -p
//! wg-infra-system-residues` sur poste Windows avant toute publication.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::{RegKey, HKEY};

use wg_domain::errors::DomainError;
use wg_domain::ports::{InstalledApplication, ResidueCandidateFolder};
use wg_domain::value_objects::FileSize;

/// Profondeur maximale de calcul de taille d'un dossier candidat — borne volontaire (jamais un parcours
/// disque non borné, docs/00 "ne jamais charger tout le disque en mémoire") ; suffisante pour la structure
/// typique d'un dossier `AppData` d'application (`Local/<App>/<Cache|Data|...>/...`).
const MAX_SIZE_WALK_DEPTH: u8 = 8;

const UNINSTALL_SUBKEYS: &[(HKEY, &str)] = &[
    (
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
    (
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
    (
        HKEY_CURRENT_USER,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
];

pub fn list_installed_applications() -> Result<Vec<InstalledApplication>, DomainError> {
    let mut apps = Vec::new();

    for (hive, subkey_path) in UNINSTALL_SUBKEYS {
        let hive_key = RegKey::predef(*hive);
        let Ok(uninstall_key) = hive_key.open_subkey(subkey_path) else {
            continue;
        };

        for subkey_name in uninstall_key.enum_keys().filter_map(Result::ok) {
            let Ok(app_key) = uninstall_key.open_subkey(&subkey_name) else {
                continue;
            };

            // Beaucoup de sous-clés `Uninstall` sont des composants système sans `DisplayName` — absence
            // traitée comme "pas une application utilisateur reconnaissable", jamais une erreur.
            let Ok(display_name) = app_key.get_value::<String, _>("DisplayName") else {
                continue;
            };
            if display_name.trim().is_empty() {
                continue;
            }

            let install_location = app_key
                .get_value::<String, _>("InstallLocation")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .map(PathBuf::from);

            apps.push(InstalledApplication {
                display_name,
                install_location,
            });
        }
    }

    Ok(apps)
}

pub fn list_candidate_folders() -> Result<Vec<ResidueCandidateFolder>, DomainError> {
    let mut folders = Vec::new();

    for root in candidate_roots() {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };

        for entry in entries.filter_map(Result::ok) {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if !metadata.is_dir() {
                continue;
            }

            let last_modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let size_bytes = directory_size(&entry.path(), MAX_SIZE_WALK_DEPTH);

            folders.push(ResidueCandidateFolder {
                path: entry.path(),
                size: FileSize::bytes(size_bytes),
                last_modified,
            });
        }
    }

    Ok(folders)
}

fn candidate_roots() -> Vec<PathBuf> {
    ["LOCALAPPDATA", "APPDATA"]
        .into_iter()
        .filter_map(|variable| std::env::var(variable).ok())
        .map(PathBuf::from)
        .collect()
}

/// Somme bornée des tailles de fichiers d'un dossier (best-effort — une erreur de lecture individuelle
/// est ignorée plutôt que fatale, même principe que `docs/01-risques-cas-limites.md §permission_denied`).
fn directory_size(path: &Path, remaining_depth: u8) -> u64 {
    if remaining_depth == 0 {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };

    entries
        .filter_map(Result::ok)
        .map(|entry| match entry.metadata() {
            Ok(metadata) if metadata.is_dir() => {
                directory_size(&entry.path(), remaining_depth - 1)
            }
            Ok(metadata) => metadata.len(),
            Err(_) => 0,
        })
        .sum()
}
