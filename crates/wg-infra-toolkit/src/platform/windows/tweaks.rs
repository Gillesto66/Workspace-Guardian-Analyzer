//! Application et restauration des réglages du catalogue.
//!
//! Avant toute écriture, l'état exact de chaque valeur concernée est capturé (valeur ou absence, et
//! existence de la clé). Cet instantané, sérialisé en JSON, constitue le `restore_data` journalisé : la
//! restauration remet le registre dans l'état d'avant, y compris la suppression des clés créées.

use serde::{Deserialize, Serialize};
use wg_domain::errors::DomainError;
use wg_domain::toolkit::actions::{TweakChange, TweakDescriptor, TweakRequest, TweakState};

use super::elevation::run_elevated;
use super::registry::{self, Hive, RegData};
use super::tweak_catalog::{self, RegEdit, TweakDef, Value, TWEAKS};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PreviousValue {
    hive: Hive,
    path: String,
    name: String,
    value: Option<RegData>,
    key_existed: bool,
}

/// Opération registre élémentaire, exécutée directement (`HKCU`) ou par lot élevé (`HKLM`).
enum RegOp {
    Write(Hive, String, String, RegData),
    DeleteValue(Hive, String, String),
    DeleteKey(Hive, String),
}

impl RegOp {
    fn hive(&self) -> Hive {
        match self {
            RegOp::Write(hive, ..) | RegOp::DeleteValue(hive, ..) | RegOp::DeleteKey(hive, _) => {
                *hive
            }
        }
    }

    fn apply_direct(&self) -> std::io::Result<()> {
        match self {
            RegOp::Write(hive, path, name, data) => registry::write(*hive, path, name, data),
            RegOp::DeleteValue(hive, path, name) => registry::delete_value(*hive, path, name),
            RegOp::DeleteKey(hive, path) => registry::delete_key(*hive, path),
        }
    }

    fn reg_exe(&self) -> String {
        match self {
            RegOp::Write(hive, path, name, data) => {
                registry::reg_exe_write(*hive, path, name, data)
            }
            RegOp::DeleteValue(hive, path, name) => {
                registry::reg_exe_delete_value(*hive, path, name)
            }
            RegOp::DeleteKey(hive, path) => registry::reg_exe_delete_key(*hive, path),
        }
    }
}

fn to_data(value: Value) -> RegData {
    match value {
        Value::Dword(number) => RegData::Dword(number),
        Value::Text(text) => RegData::Text(text.to_string()),
    }
}

fn matches(edit: &RegEdit) -> bool {
    registry::read(edit.hive, edit.path, edit.name) == Some(to_data(edit.on))
}

pub fn descriptor(def: &TweakDef) -> TweakDescriptor {
    TweakDescriptor {
        id: def.id.to_string(),
        pack: def.pack,
        label: def.label.to_string(),
        description: def.description.to_string(),
        requires_admin: def.requires_admin(),
        requires_restart: def.requires_restart,
        recommended: def.recommended,
    }
}

pub fn list() -> Vec<TweakState> {
    TWEAKS
        .iter()
        .map(|def| TweakState {
            descriptor: descriptor(def),
            enabled: def.edits.iter().all(matches),
        })
        .collect()
}

fn capture(def: &TweakDef) -> Vec<PreviousValue> {
    def.edits
        .iter()
        .map(|edit| PreviousValue {
            hive: edit.hive,
            path: edit.path.to_string(),
            name: edit.name.to_string(),
            value: registry::read(edit.hive, edit.path, edit.name),
            key_existed: registry::key_exists(edit.hive, edit.path),
        })
        .collect()
}

fn operations_for(def: &TweakDef, enabled: bool) -> Vec<RegOp> {
    if !enabled {
        if let Some((hive, key)) = def.key_removed_when_off {
            return vec![RegOp::DeleteKey(hive, key.to_string())];
        }
    }
    def.edits
        .iter()
        .map(|edit| {
            let target = if enabled { Some(edit.on) } else { edit.off };
            match target {
                Some(value) => RegOp::Write(
                    edit.hive,
                    edit.path.to_string(),
                    edit.name.to_string(),
                    to_data(value),
                ),
                None => RegOp::DeleteValue(edit.hive, edit.path.to_string(), edit.name.to_string()),
            }
        })
        .collect()
}

fn restore_operations(previous: &[PreviousValue]) -> Vec<RegOp> {
    let mut operations: Vec<RegOp> = previous
        .iter()
        .map(|value| match &value.value {
            Some(data) => RegOp::Write(
                value.hive,
                value.path.clone(),
                value.name.clone(),
                data.clone(),
            ),
            None => RegOp::DeleteValue(value.hive, value.path.clone(), value.name.clone()),
        })
        .collect();
    let mut removed_keys: Vec<(Hive, &str)> = Vec::new();
    for value in previous.iter().filter(|value| !value.key_existed) {
        if !removed_keys.contains(&(value.hive, value.path.as_str())) {
            removed_keys.push((value.hive, value.path.as_str()));
            operations.push(RegOp::DeleteKey(value.hive, value.path.clone()));
        }
    }
    operations
}

/// Exécute un lot : écritures `HKCU` en direct, écritures `HKLM` regroupées en une seule élévation.
fn execute(action: &str, operations: &[RegOp]) -> Result<(), DomainError> {
    let elevated: Vec<String> = operations
        .iter()
        .filter(|operation| operation.hive() == Hive::LocalMachine)
        .map(RegOp::reg_exe)
        .collect();
    if !elevated.is_empty() {
        let result = run_elevated(action, &elevated)?;
        if !result.success() {
            return Err(DomainError::CommandFailed {
                command: "reg".to_string(),
                message: result.output.trim().to_string(),
            });
        }
    }
    for operation in operations
        .iter()
        .filter(|operation| operation.hive() == Hive::CurrentUser)
    {
        operation
            .apply_direct()
            .map_err(|error| DomainError::CommandFailed {
                command: "registre".to_string(),
                message: error.to_string(),
            })?;
    }
    Ok(())
}

pub fn apply(requests: &[TweakRequest]) -> Result<Vec<TweakChange>, DomainError> {
    let mut changes = Vec::with_capacity(requests.len());
    let mut operations = Vec::new();
    for request in requests {
        let def =
            tweak_catalog::find(&request.tweak_id).ok_or_else(|| DomainError::UnknownItem {
                id: request.tweak_id.clone(),
            })?;
        let restore_data = serde_json::to_string(&capture(def))
            .map_err(|error| DomainError::Unexpected(error.to_string()))?;
        operations.extend(operations_for(def, request.enabled));
        changes.push(TweakChange {
            tweak_id: request.tweak_id.clone(),
            enabled: request.enabled,
            restore_data,
        });
    }
    execute("réglages Windows", &operations)?;
    Ok(changes)
}

pub fn restore(tweak_id: &str, restore_data: &str) -> Result<(), DomainError> {
    tweak_catalog::find(tweak_id).ok_or_else(|| DomainError::UnknownItem {
        id: tweak_id.to_string(),
    })?;
    let previous: Vec<PreviousValue> = serde_json::from_str(restore_data).map_err(|error| {
        DomainError::Unexpected(format!("données de restauration illisibles : {error}"))
    })?;
    execute("restauration d'un réglage", &restore_operations(&previous))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "Software\\WorkspaceGuardianTests\\Tweaks";

    #[test]
    fn restore_returns_to_the_exact_previous_state_and_removes_created_keys() {
        registry::delete_key(Hive::CurrentUser, "Software\\WorkspaceGuardianTests").unwrap();
        let previous = vec![PreviousValue {
            hive: Hive::CurrentUser,
            path: KEY.to_string(),
            name: "Flag".to_string(),
            value: None,
            key_existed: false,
        }];

        registry::write(Hive::CurrentUser, KEY, "Flag", &RegData::Dword(1)).unwrap();
        execute("test", &restore_operations(&previous)).unwrap();

        assert!(!registry::key_exists(Hive::CurrentUser, KEY));
        registry::delete_key(Hive::CurrentUser, "Software\\WorkspaceGuardianTests").unwrap();
    }

    #[test]
    fn disabling_the_classic_menu_removes_the_whole_clsid_key() {
        let def = tweak_catalog::find("classic-context-menu").unwrap();
        let operations = operations_for(def, false);
        assert_eq!(operations.len(), 1);
        assert!(
            matches!(&operations[0], RegOp::DeleteKey(_, key) if key.ends_with("50c905bae2a2}"))
        );
    }

    #[test]
    fn disabling_a_policy_deletes_the_value_instead_of_writing_one() {
        let def = tweak_catalog::find("recall").unwrap();
        assert!(matches!(
            operations_for(def, false)[0],
            RegOp::DeleteValue(..)
        ));
    }

    #[test]
    fn every_catalog_tweak_can_be_read() {
        assert_eq!(list().len(), TWEAKS.len());
    }
}
