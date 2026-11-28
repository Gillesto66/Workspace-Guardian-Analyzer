//! Services Windows : inventaire via CIM, modification réservée à une liste blanche de services
//! optionnels dont la désactivation ne compromet ni le démarrage, ni la sécurité, ni le réseau.

use serde::Deserialize;
use wg_domain::errors::DomainError;
use wg_domain::toolkit::actions::{ServiceInfo, ServiceStartMode, ServiceStatus};

use super::elevation::{cmd_line, run_elevated};
use super::powershell;

/// (nom du service, explication affichée).
const OPTIONAL_SERVICES: &[(&str, &str)] = &[
    ("DiagTrack", "Télémétrie : envoie les données de diagnostic à Microsoft."),
    ("dmwappushservice", "Routage des messages push de télémétrie."),
    ("SysMain", "Préchargement des applications (SysMain/Superfetch). Utile sur disque dur, superflu sur SSD."),
    ("WSearch", "Indexation des fichiers. La recherche reste possible, en plus lent."),
    ("MapsBroker", "Téléchargement des cartes hors connexion."),
    ("lfsvc", "Géolocalisation."),
    ("RetailDemo", "Mode démonstration des magasins."),
    ("Fax", "Télécopie."),
    ("RemoteRegistry", "Modification du registre à distance : à désactiver hors réseau d'entreprise."),
    ("WMPNetworkSvc", "Partage réseau du Lecteur Windows Media."),
    ("PhoneSvc", "Téléphonie."),
    ("WerSvc", "Rapports d'erreurs envoyés à Microsoft."),
    ("XblAuthManager", "Authentification Xbox Live (jeux Xbox uniquement)."),
    ("XblGameSave", "Sauvegardes Xbox Live dans le cloud."),
    ("XboxNetApiSvc", "Réseau Xbox Live."),
    ("XboxGipSvc", "Accessoires Xbox."),
    ("Spooler", "File d'impression : inutile sans imprimante."),
];

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CimService {
    name: String,
    display_name: Option<String>,
    state: Option<String>,
    start_mode: Option<String>,
}

const LIST_SCRIPT: &str = "ConvertTo-Json -Compress -InputObject @(Get-CimInstance Win32_Service | Select-Object Name, DisplayName, State, StartMode)";

fn optional_hint(name: &str) -> Option<&'static str> {
    OPTIONAL_SERVICES
        .iter()
        .find(|(service, _)| service.eq_ignore_ascii_case(name))
        .map(|(_, hint)| *hint)
}

fn status(raw: Option<&str>) -> ServiceStatus {
    match raw {
        Some("Running") => ServiceStatus::Running,
        Some("Stopped") => ServiceStatus::Stopped,
        _ => ServiceStatus::Other,
    }
}

fn start_mode(raw: Option<&str>) -> ServiceStartMode {
    match raw {
        Some("Auto") => ServiceStartMode::Automatic,
        Some("Manual") => ServiceStartMode::Manual,
        Some("Disabled") => ServiceStartMode::Disabled,
        _ => ServiceStartMode::Other,
    }
}

pub fn list() -> Result<Vec<ServiceInfo>, DomainError> {
    Ok(powershell::run_json::<CimService>(LIST_SCRIPT)?
        .into_iter()
        .map(|service| {
            let hint = optional_hint(&service.name);
            ServiceInfo {
                display_name: service.display_name.unwrap_or_else(|| service.name.clone()),
                status: status(service.state.as_deref()),
                start_mode: start_mode(service.start_mode.as_deref()),
                optional: hint.is_some(),
                hint: hint.map(str::to_string),
                name: service.name,
            }
        })
        .collect())
}

/// Commandes `sc.exe` du changement de mode. Désactiver arrête aussi le service ; réactiver en
/// automatique le redémarre — l'effet est immédiat, sans attendre le prochain démarrage.
fn commands(name: &str, mode: ServiceStartMode) -> Result<Vec<String>, DomainError> {
    let (start, follow_up) = match mode {
        ServiceStartMode::Automatic => ("auto", Some("start")),
        ServiceStartMode::Manual => ("demand", None),
        ServiceStartMode::Disabled => ("disabled", Some("stop")),
        ServiceStartMode::Other => {
            return Err(DomainError::Unsupported {
                feature: "mode de démarrage inconnu".to_string(),
            })
        }
    };
    let mut lines = vec![cmd_line(&["sc.exe", "config", name, "start=", start])];
    if let Some(action) = follow_up {
        // Un service déjà arrêté/démarré fait échouer `sc stop/start` : sans incidence sur le résultat.
        lines.push(format!(
            "({} || ver>nul)",
            cmd_line(&["sc.exe", action, name])
        ));
    }
    Ok(lines)
}

pub fn set_start_mode(name: &str, mode: ServiceStartMode) -> Result<(), DomainError> {
    if optional_hint(name).is_none() {
        return Err(DomainError::Unsupported {
            feature: format!("modification du service système « {name} »"),
        });
    }
    let result = run_elevated("service Windows", &commands(name, mode)?)?;
    if result.success() {
        Ok(())
    } else {
        Err(DomainError::CommandFailed {
            command: "sc.exe".to_string(),
            message: result.output,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabling_also_stops_the_service() {
        let lines = commands("DiagTrack", ServiceStartMode::Disabled).unwrap();
        assert_eq!(lines[0], "sc.exe config DiagTrack start= disabled");
        assert!(lines[1].contains("sc.exe stop DiagTrack"));
    }

    #[test]
    fn non_whitelisted_services_are_refused_before_any_elevation() {
        assert!(matches!(
            set_start_mode("RpcSs", ServiceStartMode::Disabled),
            Err(DomainError::Unsupported { .. })
        ));
    }

    #[test]
    fn whitelist_lookup_is_case_insensitive() {
        assert!(optional_hint("diagtrack").is_some());
    }
}
