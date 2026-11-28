//! Programmes au démarrage, avec le même mécanisme que le Gestionnaire des tâches : l'entrée `Run` n'est
//! jamais supprimée, seul son marqueur `StartupApproved` passe à "désactivé" (premier octet impair). La
//! désactivation est donc toujours réversible, et visible dans l'outil Windows standard.

use std::path::PathBuf;

use wg_domain::errors::DomainError;
use wg_domain::toolkit::actions::{StartupEntry, StartupScope};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

use super::elevation::run_elevated;
use super::registry::{self, Hive, RegData};

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_WOW64: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";

struct Source {
    prefix: &'static str,
    hive: Hive,
    run_key: Option<&'static str>,
    approved_subkey: &'static str,
    scope: StartupScope,
}

const SOURCES: [Source; 4] = [
    Source {
        prefix: "hkcu",
        hive: Hive::CurrentUser,
        run_key: Some(RUN),
        approved_subkey: "Run",
        scope: StartupScope::CurrentUser,
    },
    Source {
        prefix: "hklm",
        hive: Hive::LocalMachine,
        run_key: Some(RUN),
        approved_subkey: "Run",
        scope: StartupScope::AllUsers,
    },
    Source {
        prefix: "hklm32",
        hive: Hive::LocalMachine,
        run_key: Some(RUN_WOW64),
        approved_subkey: "Run32",
        scope: StartupScope::AllUsers,
    },
    Source {
        prefix: "folder",
        hive: Hive::CurrentUser,
        run_key: None,
        approved_subkey: "StartupFolder",
        scope: StartupScope::StartupFolder,
    },
];

fn approved_path(source: &Source) -> String {
    format!("{APPROVED}\\{}", source.approved_subkey)
}

/// Absence de marqueur = activé (comportement Windows) ; premier octet impair = désactivé.
fn is_enabled(source: &Source, name: &str) -> bool {
    match registry::read(source.hive, &approved_path(source), name) {
        Some(RegData::Binary(bytes)) => bytes.first().is_none_or(|flag| flag % 2 == 0),
        _ => true,
    }
}

fn run_values(source: &Source, run_key: &str) -> Vec<(String, String)> {
    let root = RegKey::predef(match source.hive {
        Hive::CurrentUser => HKEY_CURRENT_USER,
        Hive::LocalMachine => HKEY_LOCAL_MACHINE,
    });
    let Ok(key) = root.open_subkey_with_flags(run_key, KEY_READ) else {
        return Vec::new();
    };
    key.enum_values()
        .filter_map(Result::ok)
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, value)| (name, value.to_string().trim_matches('"').to_string()))
        .collect()
}

fn startup_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| {
        PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
    })
}

fn folder_entries() -> Vec<(String, String)> {
    let Some(folder) = startup_folder() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&folder) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name() != "desktop.ini")
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.path().to_string_lossy().into_owned(),
            )
        })
        .collect()
}

pub fn list() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    for source in &SOURCES {
        let values = match source.run_key {
            Some(run_key) => run_values(source, run_key),
            None => folder_entries(),
        };
        for (name, command) in values {
            entries.push(StartupEntry {
                id: format!("{}:{name}", source.prefix),
                enabled: is_enabled(source, &name),
                name: display_name(&name),
                command,
                scope: source.scope,
                requires_admin: source.hive == Hive::LocalMachine,
            });
        }
    }
    entries.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    entries
}

fn display_name(raw: &str) -> String {
    raw.strip_suffix(".lnk").unwrap_or(raw).to_string()
}

/// Marqueur `StartupApproved` : 12 octets, premier octet 2 (activé) ou 3 (désactivé).
fn approval_marker(enabled: bool) -> RegData {
    let mut bytes = vec![0_u8; 12];
    bytes[0] = if enabled { 2 } else { 3 };
    RegData::Binary(bytes)
}

pub fn set_enabled(entry_id: &str, enabled: bool) -> Result<(), DomainError> {
    let unknown = || DomainError::UnknownItem {
        id: entry_id.to_string(),
    };
    let (prefix, name) = entry_id.split_once(':').ok_or_else(unknown)?;
    let source = SOURCES
        .iter()
        .find(|source| source.prefix == prefix)
        .ok_or_else(unknown)?;
    if !list().iter().any(|entry| entry.id == entry_id) {
        return Err(unknown());
    }

    let path = approved_path(source);
    let marker = approval_marker(enabled);
    match source.hive {
        Hive::CurrentUser => registry::write(source.hive, &path, name, &marker).map_err(|error| {
            DomainError::CommandFailed {
                command: "registre".to_string(),
                message: error.to_string(),
            }
        }),
        Hive::LocalMachine => {
            let line = registry::reg_exe_write(source.hive, &path, name, &marker);
            let result = run_elevated("programme au démarrage", &[line])?;
            if result.success() {
                Ok(())
            } else {
                Err(DomainError::CommandFailed {
                    command: "reg".to_string(),
                    message: result.output,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_follow_the_task_manager_convention() {
        assert_eq!(
            approval_marker(true),
            RegData::Binary({
                let mut bytes = vec![0; 12];
                bytes[0] = 2;
                bytes
            })
        );
        let RegData::Binary(disabled) = approval_marker(false) else {
            panic!("marqueur binaire attendu");
        };
        assert_eq!(disabled[0] % 2, 1);
    }

    #[test]
    fn unknown_entries_are_rejected() {
        assert!(set_enabled("nope", false).is_err());
        assert!(set_enabled("hkcu:WorkspaceGuardianDoesNotExist", false).is_err());
    }

    #[test]
    fn listing_never_fails() {
        let entries = list();
        assert!(entries.iter().all(|entry| entry.id.contains(':')));
    }
}
