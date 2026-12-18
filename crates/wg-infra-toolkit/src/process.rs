//! Exécution de commandes système sans fenêtre console, sortie capturée. Les programmes et arguments
//! viennent exclusivement des catalogues figés de cette crate — jamais d'une saisie utilisateur.

use std::process::Command;
use std::time::Instant;

use wg_domain::errors::DomainError;

pub struct CommandResult {
    pub exit_code: Option<i32>,
    pub output: String,
}

impl CommandResult {
    pub fn success(&self) -> bool {
        self.exit_code == Some(0)
    }
}

pub fn run_hidden(program: &str, args: &[&str]) -> Result<CommandResult, DomainError> {
    let mut command = Command::new(program);
    command.args(args);
    hide_console(&mut command);
    let output = command
        .output()
        .map_err(|error| DomainError::CommandFailed {
            command: program.to_string(),
            message: error.to_string(),
        })?;

    let mut text = decode(&output.stdout);
    let stderr = decode(&output.stderr);
    if !stderr.trim().is_empty() {
        text.push('\n');
        text.push_str(&stderr);
    }
    Ok(CommandResult {
        exit_code: output.status.code(),
        output: text,
    })
}

/// Lance un programme sans attendre sa fin (désinstalleur officiel, fenêtre de l'application).
pub fn spawn_detached(program: &str, args: &[&str]) -> Result<(), DomainError> {
    let mut command = Command::new(program);
    command.args(args);
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| DomainError::CommandFailed {
            command: program.to_string(),
            message: error.to_string(),
        })
}

pub fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Les outils Windows (`sfc`, `DISM`) écrivent en UTF-16 quand leur sortie est redirigée, les autres
/// en UTF-8 ou dans la page de code OEM de la console (`ipconfig`, `netsh`) : UTF-16 est détecté par la
/// présence d'octets nuls, puis UTF-8 strict est tenté, et la page OEM sert de dernier recours.
pub fn decode(bytes: &[u8]) -> String {
    let looks_utf16 = bytes.len() >= 2
        && bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count() * 2 > bytes.len() / 2;
    if looks_utf16 {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&units).replace('\u{feff}', "");
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => decode_oem(bytes),
    }
}

#[cfg(windows)]
fn decode_oem(bytes: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP};

    let Ok(length) = i32::try_from(bytes.len()) else {
        return String::from_utf8_lossy(bytes).into_owned();
    };
    // SAFETY : premier appel avec un tampon nul pour obtenir la taille requise, second appel avec un
    // tampon d'exactement cette taille ; `bytes` reste valide pendant les deux appels.
    unsafe {
        let needed =
            MultiByteToWideChar(CP_OEMCP, 0, bytes.as_ptr(), length, std::ptr::null_mut(), 0);
        let Ok(capacity) = usize::try_from(needed) else {
            return String::from_utf8_lossy(bytes).into_owned();
        };
        let mut wide = vec![0_u16; capacity];
        let written = MultiByteToWideChar(
            CP_OEMCP,
            0,
            bytes.as_ptr(),
            length,
            wide.as_mut_ptr(),
            needed,
        );
        wide.truncate(usize::try_from(written).unwrap_or(0));
        String::from_utf16_lossy(&wide)
    }
}

#[cfg(not(windows))]
fn decode_oem(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(windows)]
fn hide_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_command: &mut Command) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf16_le_output() {
        let bytes: Vec<u8> = "OK é".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode(&bytes), "OK é");
    }

    #[test]
    fn decodes_utf8_output() {
        assert_eq!(decode("terminé".as_bytes()), "terminé");
    }
}
