//! Programmes intouchables : endormir, geler ou fermer l'un d'eux rendrait la session inutilisable ou
//! désactiverait une protection. La liste est ici, dans le domaine, pour qu'aucun adaptateur ni aucune
//! interface ne puisse l'ignorer.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProtectionReason {
    /// Composant de Windows.
    System,
    /// Antivirus ou pare-feu.
    Security,
    /// Moteur partagé par plusieurs applications, dont Workspace Guardian.
    SharedComponent,
    /// Workspace Guardian lui-même, ou le terminal qui l'exécute.
    WorkspaceGuardian,
}

/// Processus critiques de Windows, reconnus même quand leur chemin n'est pas lisible.
const SYSTEM: &[&str] = &[
    "applicationframehost.exe",
    "audiodg.exe",
    "conhost.exe",
    "csrss.exe",
    "ctfmon.exe",
    "dllhost.exe",
    "dwm.exe",
    "explorer.exe",
    "fontdrvhost.exe",
    "lockapp.exe",
    "logonui.exe",
    "lsaiso.exe",
    "lsass.exe",
    "memory compression",
    "registry",
    "runtimebroker.exe",
    "searchhost.exe",
    "services.exe",
    "shellexperiencehost.exe",
    "shellhost.exe",
    "sihost.exe",
    "smss.exe",
    "spoolsv.exe",
    "startmenuexperiencehost.exe",
    "svchost.exe",
    "system",
    "taskhostw.exe",
    "taskmgr.exe",
    "textinputhost.exe",
    "userinit.exe",
    "wininit.exe",
    "winlogon.exe",
    "wudfhost.exe",
];

const SECURITY: &[&str] = &[
    "avastui.exe",
    "avgui.exe",
    "avp.exe",
    "avpui.exe",
    "bdagent.exe",
    "egui.exe",
    "ekrn.exe",
    "malwarebytes.exe",
    "mbam.exe",
    "mbamtray.exe",
    "mcshield.exe",
    "mcuicnt.exe",
    "mpdefendercoreservice.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "nortonsecurity.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
];

const SHARED: &[&str] = &["msedgewebview2.exe"];

/// `windows_directory` : dossier de Windows (`C:\Windows`). Tout exécutable situé dessous est un composant
/// du système. Un chemin illisible vaut protection : Windows refuse l'accès aux processus qui ne doivent pas
/// être touchés.
pub fn protection_for_executable(
    app_id: &str,
    executable: Option<&str>,
    windows_directory: &str,
) -> Option<ProtectionReason> {
    let id = app_id.to_lowercase();
    if SECURITY.contains(&id.as_str()) {
        return Some(ProtectionReason::Security);
    }
    if SYSTEM.contains(&id.as_str()) {
        return Some(ProtectionReason::System);
    }
    if SHARED.contains(&id.as_str()) {
        return Some(ProtectionReason::SharedComponent);
    }
    let Some(path) = executable else {
        return Some(ProtectionReason::System);
    };
    let path = path.to_lowercase();
    if path.contains("\\windows defender") {
        return Some(ProtectionReason::Security);
    }
    let windows_prefix = format!("{}\\", windows_directory.trim_end_matches('\\')).to_lowercase();
    path.starts_with(&windows_prefix)
        .then_some(ProtectionReason::System)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS: &str = "C:\\Windows";

    #[test]
    fn critical_processes_are_protected_whatever_their_case_or_path() {
        assert_eq!(
            protection_for_executable("Explorer.EXE", Some("D:\\fake\\explorer.exe"), WINDOWS),
            Some(ProtectionReason::System)
        );
        assert_eq!(
            protection_for_executable("msmpeng.exe", None, WINDOWS),
            Some(ProtectionReason::Security)
        );
        assert_eq!(
            protection_for_executable(
                "msedgewebview2.exe",
                Some("C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\msedgewebview2.exe"),
                WINDOWS
            ),
            Some(ProtectionReason::SharedComponent)
        );
    }

    #[test]
    fn anything_under_the_windows_directory_is_protected() {
        assert_eq!(
            protection_for_executable("foo.exe", Some("c:\\WINDOWS\\System32\\foo.exe"), WINDOWS),
            Some(ProtectionReason::System)
        );
        assert_eq!(
            protection_for_executable("foo.exe", Some("C:\\WindowsTools\\foo.exe"), WINDOWS),
            None
        );
    }

    #[test]
    fn an_unreadable_path_is_protected() {
        assert_eq!(
            protection_for_executable("mystery.exe", None, WINDOWS),
            Some(ProtectionReason::System)
        );
    }

    #[test]
    fn ordinary_applications_are_not_protected() {
        assert_eq!(
            protection_for_executable(
                "chrome.exe",
                Some("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
                WINDOWS
            ),
            None
        );
    }
}
