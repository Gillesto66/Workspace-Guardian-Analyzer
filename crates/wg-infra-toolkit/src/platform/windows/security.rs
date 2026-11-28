//! Indicateurs de sécurité : antivirus actif (Centre de sécurité Windows, tous éditeurs confondus),
//! pare-feu actif sur tous les profils, redémarrage en attente (clés de Windows Update et du servicing).

use serde::Deserialize;
use wg_domain::toolkit::system::SecurityStatus;

use super::powershell;
use super::registry::{self, Hive};

const REBOOT_KEYS: [&str; 2] = [
    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending",
    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired",
];

/// `productState` du Centre de sécurité : le quartet 12-15 vaut 1 quand la protection est active.
const SECURITY_SCRIPT: &str = "$av = @(Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntivirusProduct -ErrorAction SilentlyContinue); $fw = @(Get-NetFirewallProfile -ErrorAction SilentlyContinue); ConvertTo-Json -Compress -InputObject @([pscustomobject]@{ Antivirus = $(if ($av.Count -gt 0) { [bool](@($av | Where-Object { (($_.productState -shr 12) -band 0xF) -eq 1 }).Count) } else { $null }); Firewall = $(if ($fw.Count -gt 0) { -not [bool](@($fw | Where-Object { -not $_.Enabled }).Count) } else { $null }) })";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SecurityProbe {
    antivirus: Option<bool>,
    firewall: Option<bool>,
}

pub fn security_status() -> SecurityStatus {
    let probe = powershell::run_json::<SecurityProbe>(SECURITY_SCRIPT)
        .inspect_err(|error| tracing::warn!(%error, "état de sécurité illisible"))
        .ok()
        .and_then(|probes| probes.into_iter().next());
    SecurityStatus {
        antivirus_enabled: probe.as_ref().and_then(|probe| probe.antivirus),
        firewall_enabled: probe.as_ref().and_then(|probe| probe.firewall),
        pending_reboot: Some(
            REBOOT_KEYS
                .iter()
                .any(|key| registry::key_exists(Hive::LocalMachine, key)),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reboot_state_is_always_known_on_windows() {
        assert!(security_status().pending_reboot.is_some());
    }
}
