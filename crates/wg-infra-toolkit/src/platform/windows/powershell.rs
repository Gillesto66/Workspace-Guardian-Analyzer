//! Appels PowerShell pour les informations sans API Rust simple (Centre de sécurité, services, applis
//! du Store). Le script est passé via `-EncodedCommand` (UTF-16LE en base64) : aucun problème
//! d'échappement de guillemets entre Rust, `cmd.exe` et PowerShell.

use serde::de::DeserializeOwned;
use wg_domain::errors::DomainError;

use crate::process::{run_hidden, CommandResult};

pub fn run(script: &str) -> Result<CommandResult, DomainError> {
    let prelude =
        "$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.Encoding]::UTF8;";
    let encoded = base64(
        &format!("{prelude}{script}")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<u8>>(),
    );
    run_hidden(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            &encoded,
        ],
    )
}

/// Exécute un script qui écrit un tableau JSON (`ConvertTo-Json -InputObject @(...)`) et le désérialise.
pub fn run_json<T: DeserializeOwned>(script: &str) -> Result<Vec<T>, DomainError> {
    let result = run(script)?;
    let text = result.output.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Vec<T>>(text).map_err(|error| DomainError::CommandFailed {
        command: "powershell".to_string(),
        message: format!("réponse JSON illisible : {error}"),
    })
}

/// Chaîne PowerShell littérale (apostrophes doublées).
pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        let packed = (u32::from(first) << 16) | (u32::from(second) << 8) | u32::from(third);
        let sextet = |shift: u32| char::from(ALPHABET[((packed >> shift) & 0x3f) as usize]);
        encoded.push(sextet(18));
        encoded.push(sextet(12));
        encoded.push(if chunk.len() > 1 { sextet(6) } else { '=' });
        encoded.push(if chunk.len() > 2 { sextet(0) } else { '=' });
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn quote_doubles_apostrophes() {
        assert_eq!(quote("C:\\l'été"), "'C:\\l''été'");
    }

    #[test]
    fn runs_an_encoded_script() {
        let result = run("Write-Output 'été'").unwrap();
        assert!(result.success());
        assert_eq!(result.output.trim(), "été");
    }
}
