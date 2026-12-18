//! Accès registre : lecture/écriture directe pour `HKCU` (droits utilisateur), génération de lignes
//! `reg.exe` pour `HKLM` (exécutées sous élévation, voir `elevation`).

use serde::{Deserialize, Serialize};
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::{RegKey, RegValue};

use super::elevation::cmd_arg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hive {
    CurrentUser,
    LocalMachine,
}

impl Hive {
    fn root(self) -> RegKey {
        RegKey::predef(match self {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        })
    }

    fn reg_exe_root(self) -> &'static str {
        match self {
            Hive::CurrentUser => "HKCU",
            Hive::LocalMachine => "HKLM",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegData {
    Dword(u32),
    Text(String),
    Binary(Vec<u8>),
}

pub fn read(hive: Hive, path: &str, name: &str) -> Option<RegData> {
    let key = hive.root().open_subkey_with_flags(path, KEY_READ).ok()?;
    let raw = key.get_raw_value(name).ok()?;
    match raw.vtype {
        RegType::REG_DWORD => key.get_value::<u32, _>(name).ok().map(RegData::Dword),
        RegType::REG_SZ | RegType::REG_EXPAND_SZ => {
            key.get_value::<String, _>(name).ok().map(RegData::Text)
        }
        _ => Some(RegData::Binary(raw.bytes)),
    }
}

pub fn key_exists(hive: Hive, path: &str) -> bool {
    hive.root().open_subkey_with_flags(path, KEY_READ).is_ok()
}

pub fn write(hive: Hive, path: &str, name: &str, data: &RegData) -> std::io::Result<()> {
    let (key, _) = hive.root().create_subkey(path)?;
    match data {
        RegData::Dword(value) => key.set_value(name, value),
        RegData::Text(value) => key.set_value(name, value),
        RegData::Binary(bytes) => key.set_raw_value(
            name,
            &RegValue {
                bytes: bytes.clone(),
                vtype: RegType::REG_BINARY,
            },
        ),
    }
}

pub fn delete_value(hive: Hive, path: &str, name: &str) -> std::io::Result<()> {
    match hive.root().open_subkey_with_flags(path, KEY_WRITE) {
        Ok(key) => ignore_not_found(key.delete_value(name)),
        Err(error) => ignore_not_found(Err(error)),
    }
}

pub fn delete_key(hive: Hive, path: &str) -> std::io::Result<()> {
    ignore_not_found(hive.root().delete_subkey_all(path))
}

fn ignore_not_found(result: std::io::Result<()>) -> std::io::Result<()> {
    match result {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn reg_key(hive: Hive, path: &str) -> String {
    cmd_arg(&format!("{}\\{path}", hive.reg_exe_root()))
}

fn value_switch(name: &str) -> String {
    if name.is_empty() {
        "/ve".to_string()
    } else {
        format!("/v {}", cmd_arg(name))
    }
}

pub fn reg_exe_write(hive: Hive, path: &str, name: &str, data: &RegData) -> String {
    let (kind, value) = match data {
        RegData::Dword(value) => ("REG_DWORD", value.to_string()),
        RegData::Text(value) => ("REG_SZ", value.clone()),
        RegData::Binary(bytes) => (
            "REG_BINARY",
            bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
        ),
    };
    format!(
        "reg add {} {} /t {kind} /d \"{value}\" /f",
        reg_key(hive, path),
        value_switch(name)
    )
}

/// `reg delete` échoue si la valeur n'existe pas : l'échec est neutralisé (`|| ver>nul`) pour qu'une
/// valeur déjà absente ne fasse pas échouer tout le lot.
pub fn reg_exe_delete_value(hive: Hive, path: &str, name: &str) -> String {
    format!(
        "(reg delete {} {} /f || ver>nul)",
        reg_key(hive, path),
        value_switch(name)
    )
}

pub fn reg_exe_delete_key(hive: Hive, path: &str) -> String {
    format!("(reg delete {} /f || ver>nul)", reg_key(hive, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: &str = "Software\\WorkspaceGuardianTests\\Registry";

    #[test]
    fn writes_reads_and_deletes_values_under_hkcu() {
        write(Hive::CurrentUser, TEST_KEY, "Flag", &RegData::Dword(7)).unwrap();
        write(
            Hive::CurrentUser,
            TEST_KEY,
            "Label",
            &RegData::Text("été".to_string()),
        )
        .unwrap();
        assert_eq!(
            read(Hive::CurrentUser, TEST_KEY, "Flag"),
            Some(RegData::Dword(7))
        );
        assert_eq!(
            read(Hive::CurrentUser, TEST_KEY, "Label"),
            Some(RegData::Text("été".to_string()))
        );

        delete_value(Hive::CurrentUser, TEST_KEY, "Flag").unwrap();
        delete_value(Hive::CurrentUser, TEST_KEY, "Flag").unwrap();
        assert_eq!(read(Hive::CurrentUser, TEST_KEY, "Flag"), None);

        delete_key(Hive::CurrentUser, "Software\\WorkspaceGuardianTests").unwrap();
        assert!(!key_exists(Hive::CurrentUser, TEST_KEY));
    }

    #[test]
    fn reg_exe_lines_use_the_default_value_switch_for_empty_names() {
        let line = reg_exe_write(
            Hive::LocalMachine,
            "SOFTWARE\\Policies\\X",
            "",
            &RegData::Text(String::new()),
        );
        assert_eq!(
            line,
            "reg add HKLM\\SOFTWARE\\Policies\\X /ve /t REG_SZ /d \"\" /f"
        );
        assert!(
            reg_exe_write(Hive::LocalMachine, "A", "B", &RegData::Binary(vec![3, 0]))
                .contains("/t REG_BINARY /d \"0300\"")
        );
    }
}
