//! Élévation administrateur à la demande (docs/adr/0017 §Élévation).
//!
//! Workspace Guardian tourne sans droits administrateur. Une action qui en a besoin écrit ses commandes
//! dans un script `.cmd` temporaire, puis le lance via `Start-Process -Verb RunAs` : Windows affiche une
//! seule invite UAC pour tout le lot, la sortie est recueillie dans un fichier journal temporaire (un
//! processus élevé ne peut pas écrire dans les tubes d'un processus non élevé), puis les deux fichiers
//! sont supprimés. Si le processus courant est déjà élevé (terminal administrateur), le script est
//! exécuté directement, sans invite.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use wg_domain::errors::DomainError;

use super::powershell;
use crate::process::{decode, run_hidden, CommandResult};

/// Code renvoyé par `Start-Process` quand l'utilisateur refuse l'invite UAC (`ERROR_CANCELLED`).
const ERROR_CANCELLED: i32 = 1223;

pub fn is_elevated() -> bool {
    // SAFETY : `IsUserAnAdmin` ne prend aucun argument et ne lit que le jeton du processus courant.
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

/// Exécute `commands` (lignes de commande `cmd.exe` déjà formées à partir des catalogues) sous une
/// seule élévation. Le code de sortie vaut 0 seulement si toutes les commandes ont réussi.
pub fn run_elevated(action: &str, commands: &[String]) -> Result<CommandResult, DomainError> {
    let stem = temp_stem();
    let script_path = stem.with_extension("cmd");
    let log_path = stem.with_extension("log");
    std::fs::write(&script_path, build_script(commands, &log_path)).map_err(|error| {
        DomainError::Io {
            path: script_path.clone(),
            message: error.to_string(),
        }
    })?;

    let script = script_path.to_string_lossy().into_owned();
    let result = if is_elevated() {
        run_hidden("cmd.exe", &["/d", "/c", &script])
    } else {
        powershell::run(&format!(
            "try {{ $p = Start-Process -FilePath {} -Verb RunAs -WindowStyle Hidden -Wait -PassThru; exit $p.ExitCode }} catch {{ exit {ERROR_CANCELLED} }}",
            powershell::quote(&script)
        ))
    };

    let log = std::fs::read(&log_path)
        .map(|bytes| decode(&bytes))
        .unwrap_or_default();
    let _ = std::fs::remove_file(&script_path);
    let _ = std::fs::remove_file(&log_path);

    let mut result = result?;
    if result.exit_code == Some(ERROR_CANCELLED) {
        return Err(DomainError::ElevationDenied {
            action: action.to_string(),
        });
    }
    result.output = log;
    Ok(result)
}

fn build_script(commands: &[String], log_path: &std::path::Path) -> String {
    let log = log_path.to_string_lossy();
    let mut script = String::from("@echo off\r\nchcp 65001 >nul\r\nset WG_STATUS=0\r\n");
    for command in commands {
        script.push_str(&format!(
            "{command} >> \"{log}\" 2>&1 || set WG_STATUS=1\r\n"
        ));
    }
    script.push_str("exit /b %WG_STATUS%\r\n");
    script
}

fn temp_stem() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    std::env::temp_dir().join(format!("wg-toolkit-{}-{nanos}", std::process::id()))
}

/// Entoure un argument de guillemets `cmd.exe` s'il contient un espace.
pub fn cmd_arg(argument: &str) -> String {
    if argument.contains([' ', '&', '(', ')']) {
        format!("\"{argument}\"")
    } else {
        argument.to_string()
    }
}

pub fn cmd_line(argv: &[&str]) -> String {
    argv.iter()
        .map(|argument| cmd_arg(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_tracks_the_failure_of_any_command() {
        let script = build_script(
            &["sfc /scannow".to_string(), "ipconfig /flushdns".to_string()],
            std::path::Path::new("C:\\t\\x.log"),
        );
        assert_eq!(script.matches("|| set WG_STATUS=1").count(), 2);
        assert!(script.ends_with("exit /b %WG_STATUS%\r\n"));
    }

    #[test]
    fn arguments_with_spaces_are_quoted() {
        assert_eq!(
            cmd_line(&["reg", "add", "HKLM\\A B", "/f"]),
            "reg add \"HKLM\\A B\" /f"
        );
    }
}
