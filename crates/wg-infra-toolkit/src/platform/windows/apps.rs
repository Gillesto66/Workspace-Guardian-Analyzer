//! Applications installées : programmes de bureau (clés `Uninstall`) et applications du Store
//! (`Get-AppxPackage`). La désinstallation lance toujours le désinstalleur officiel — celui-ci affiche sa
//! propre confirmation et gère sa propre élévation.

use std::os::windows::process::CommandExt;
use std::process::Command;

use serde::Deserialize;
use wg_domain::errors::DomainError;
use wg_domain::toolkit::actions::{AppKind, InstalledAppInfo};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

use super::powershell;

const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
const UNINSTALL_WOW64: &str =
    "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall";

const DESKTOP_SOURCES: [(&str, isize, &str); 3] = [
    ("hklm", HKEY_LOCAL_MACHINE, UNINSTALL),
    ("hklm32", HKEY_LOCAL_MACHINE, UNINSTALL_WOW64),
    ("hkcu", HKEY_CURRENT_USER, UNINSTALL),
];

struct DesktopApp {
    info: InstalledAppInfo,
    uninstall_command: String,
}

fn desktop_apps() -> Vec<DesktopApp> {
    let mut apps = Vec::new();
    for (prefix, hive, path) in DESKTOP_SOURCES {
        let Ok(root) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_READ) else {
            continue;
        };
        for key_name in root.enum_keys().filter_map(Result::ok) {
            let Ok(key) = root.open_subkey_with_flags(&key_name, KEY_READ) else {
                continue;
            };
            let text = |name: &str| {
                key.get_value::<String, _>(name)
                    .ok()
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            };
            let is_component = key.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1
                || text("ParentKeyName").is_some();
            let (Some(name), Some(uninstall_command), false) =
                (text("DisplayName"), text("UninstallString"), is_component)
            else {
                continue;
            };
            let size_kib = key.get_value::<u32, _>("EstimatedSize").ok();
            apps.push(DesktopApp {
                info: InstalledAppInfo {
                    id: format!("{prefix}:{key_name}"),
                    name,
                    kind: AppKind::Desktop,
                    publisher: text("Publisher"),
                    version: text("DisplayVersion"),
                    estimated_size_bytes: size_kib.map(|kib| u64::from(kib) * 1024),
                    install_date: text("InstallDate").map(|date| format_install_date(&date)),
                },
                uninstall_command,
            });
        }
    }
    apps
}

/// `InstallDate` est stocké au format `AAAAMMJJ` ; toute autre forme est conservée telle quelle.
fn format_install_date(raw: &str) -> String {
    if raw.len() == 8 && raw.chars().all(|character| character.is_ascii_digit()) {
        format!("{}-{}-{}", &raw[0..4], &raw[4..6], &raw[6..8])
    } else {
        raw.to_string()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StorePackage {
    name: String,
    package_full_name: String,
    publisher_display_name: Option<String>,
    version: Option<String>,
}

const STORE_SCRIPT: &str = "$p = Get-AppxPackage -PackageTypeFilter Main | Where-Object { -not $_.NonRemovable -and $_.SignatureKind -eq 'Store' } | ForEach-Object { $m = Get-AppxPackageManifest $_ -ErrorAction SilentlyContinue; [pscustomobject]@{ Name = $(if ($m.Package.Properties.DisplayName -and $m.Package.Properties.DisplayName -notlike 'ms-resource:*') { $m.Package.Properties.DisplayName } else { $_.Name }); PackageFullName = $_.PackageFullName; PublisherDisplayName = $m.Package.Properties.PublisherDisplayName; Version = $_.Version } }; ConvertTo-Json -Compress -InputObject @($p)";

fn store_apps() -> Vec<InstalledAppInfo> {
    match powershell::run_json::<StorePackage>(STORE_SCRIPT) {
        Ok(packages) => packages
            .into_iter()
            .map(|package| InstalledAppInfo {
                id: format!("store:{}", package.package_full_name),
                name: package.name,
                kind: AppKind::Store,
                publisher: package.publisher_display_name,
                version: package.version,
                estimated_size_bytes: None,
                install_date: None,
            })
            .collect(),
        Err(error) => {
            tracing::warn!(%error, "applications du Store illisibles");
            Vec::new()
        }
    }
}

pub fn list() -> Vec<InstalledAppInfo> {
    let mut apps: Vec<InstalledAppInfo> = desktop_apps().into_iter().map(|app| app.info).collect();
    apps.extend(store_apps());
    apps
}

pub fn uninstall(app_id: &str) -> Result<(), DomainError> {
    let unknown = || DomainError::UnknownItem {
        id: app_id.to_string(),
    };
    if let Some(full_name) = app_id.strip_prefix("store:") {
        if !store_apps().iter().any(|app| app.id == app_id) {
            return Err(unknown());
        }
        let result = powershell::run(&format!(
            "Remove-AppxPackage -Package {}",
            powershell::quote(full_name)
        ))?;
        return if result.success() {
            Ok(())
        } else {
            Err(DomainError::CommandFailed {
                command: "Remove-AppxPackage".to_string(),
                message: result.output,
            })
        };
    }

    let app = desktop_apps()
        .into_iter()
        .find(|app| app.info.id == app_id)
        .ok_or_else(unknown)?;
    // La chaîne `UninstallString` est une ligne de commande complète écrite par l'installeur
    // (`"C:\…\unins000.exe"`, `MsiExec.exe /X{GUID}`) : elle est confiée telle quelle à `cmd /c start`,
    // exactement comme le fait le panneau « Applications installées » de Windows.
    // `raw_arg` : la ligne est transmise sans le ré-échappement des guillemets que Rust applique aux
    // arguments ordinaires, et que `cmd.exe` ne sait pas interpréter.
    let mut command = Command::new("cmd.exe");
    command.raw_arg(format!("/d /c start \"\" {}", app.uninstall_command));
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| DomainError::CommandFailed {
            command: app.uninstall_command.clone(),
            message: error.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_dates_are_formatted_as_iso() {
        assert_eq!(format_install_date("20260130"), "2026-01-30");
        assert_eq!(format_install_date("30/01/2026"), "30/01/2026");
    }

    #[test]
    fn desktop_inventory_has_unique_ids() {
        let apps = desktop_apps();
        let mut ids: Vec<&str> = apps.iter().map(|app| app.info.id.as_str()).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len());
    }
}
