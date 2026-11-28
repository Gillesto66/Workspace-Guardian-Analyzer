//! Catalogue figé des opérations de maintenance Windows (packs Réparer, Accélérer, Libérer de l'espace,
//! Personnaliser). Les opérations administrateur passent par une seule élévation ; les autres sont
//! exécutées directement, sortie capturée.

use std::time::Instant;

use wg_domain::errors::DomainError;
use wg_domain::toolkit::actions::{
    truncate_output, ActionPack, MaintenanceDescriptor, MaintenanceOutcome,
};

use super::elevation::{cmd_line, run_elevated};
use crate::process::{elapsed_ms, run_hidden, spawn_detached};

enum Step {
    /// Commande attendue jusqu'à sa fin.
    Run(&'static [&'static str]),
    /// Programme lancé sans attente (ex. relance de l'Explorateur, qui ne se termine jamais).
    Launch(&'static [&'static str]),
}

struct MaintenanceDef {
    id: &'static str,
    pack: ActionPack,
    label: &'static str,
    description: &'static str,
    requires_admin: bool,
    requires_restart: bool,
    estimated_seconds: u32,
    steps: &'static [Step],
}

use ActionPack::{FreeSpace, Personalize, Repair, SpeedUp};

static ACTIONS: &[MaintenanceDef] = &[
    MaintenanceDef {
        id: "restore-point",
        pack: Repair,
        label: "Créer un point de restauration",
        description: "Instantané système auquel revenir si un réglage pose problème. Nécessite la protection du système activée.",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 60,
        steps: &[Step::Run(&["powershell.exe", "-NoProfile", "-Command", "Checkpoint-Computer -Description 'Workspace Guardian' -RestorePointType MODIFY_SETTINGS"])],
    },
    MaintenanceDef {
        id: "sfc-scan",
        pack: Repair,
        label: "Réparer les fichiers système",
        description: "Vérifie l'intégrité des fichiers protégés de Windows et remplace ceux qui sont corrompus (sfc /scannow).",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 900,
        steps: &[Step::Run(&["sfc.exe", "/scannow"])],
    },
    MaintenanceDef {
        id: "dism-restore-health",
        pack: Repair,
        label: "Réparer l'image Windows",
        description: "Répare le magasin de composants depuis Windows Update (DISM /RestoreHealth). À lancer si la réparation des fichiers système échoue.",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 1200,
        steps: &[Step::Run(&["DISM.exe", "/Online", "/Cleanup-Image", "/RestoreHealth"])],
    },
    MaintenanceDef {
        id: "defender-quick-scan",
        pack: Repair,
        label: "Analyse antivirus rapide",
        description: "Lance une analyse rapide Microsoft Defender des emplacements les plus exposés.",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 300,
        steps: &[Step::Run(&["powershell.exe", "-NoProfile", "-Command", "Start-MpScan -ScanType QuickScan"])],
    },
    MaintenanceDef {
        id: "firewall-enable",
        pack: Repair,
        label: "Réactiver le pare-feu",
        description: "Active le pare-feu Windows sur tous les profils réseau (domaine, privé, public).",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 5,
        steps: &[Step::Run(&["netsh.exe", "advfirewall", "set", "allprofiles", "state", "on"])],
    },
    MaintenanceDef {
        id: "dns-flush",
        pack: Repair,
        label: "Vider le cache DNS",
        description: "Corrige les sites qui ne s'ouvrent plus après un changement de réseau ou de serveur.",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 2,
        steps: &[Step::Run(&["ipconfig.exe", "/flushdns"])],
    },
    MaintenanceDef {
        id: "network-reset",
        pack: Repair,
        label: "Réinitialiser le réseau",
        description: "Réinitialise Winsock et la pile TCP/IP. À utiliser quand Internet ne fonctionne plus malgré une connexion active. Redémarrage requis.",
        requires_admin: true,
        requires_restart: true,
        estimated_seconds: 10,
        steps: &[
            Step::Run(&["netsh.exe", "winsock", "reset"]),
            Step::Run(&["netsh.exe", "int", "ip", "reset"]),
        ],
    },
    MaintenanceDef {
        id: "store-cache-reset",
        pack: Repair,
        label: "Réparer le Microsoft Store",
        description: "Vide le cache du Store (wsreset) quand les téléchargements ou mises à jour d'applis restent bloqués.",
        requires_admin: false,
        requires_restart: false,
        estimated_seconds: 30,
        steps: &[Step::Run(&["wsreset.exe"])],
    },
    MaintenanceDef {
        id: "power-high-performance",
        pack: SpeedUp,
        label: "Plan d'alimentation Performances élevées",
        description: "Le processeur reste à pleine fréquence. Consomme davantage sur batterie.",
        requires_admin: false,
        requires_restart: false,
        estimated_seconds: 2,
        steps: &[Step::Run(&["powercfg.exe", "/setactive", "SCHEME_MIN"])],
    },
    MaintenanceDef {
        id: "power-balanced",
        pack: SpeedUp,
        label: "Plan d'alimentation Équilibré",
        description: "Rétablit le plan par défaut de Windows.",
        requires_admin: false,
        requires_restart: false,
        estimated_seconds: 2,
        steps: &[Step::Run(&["powercfg.exe", "/setactive", "SCHEME_BALANCED"])],
    },
    MaintenanceDef {
        id: "drive-optimize",
        pack: SpeedUp,
        label: "Optimiser les disques",
        description: "TRIM pour les SSD, défragmentation pour les disques durs (outil Windows « Optimiser les lecteurs »).",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 300,
        steps: &[Step::Run(&["defrag.exe", "/C", "/O"])],
    },
    MaintenanceDef {
        id: "dism-component-cleanup",
        pack: FreeSpace,
        label: "Nettoyer les composants Windows Update",
        description: "Supprime les anciennes versions de composants remplacées par les mises à jour (DISM /StartComponentCleanup).",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 600,
        steps: &[Step::Run(&["DISM.exe", "/Online", "/Cleanup-Image", "/StartComponentCleanup"])],
    },
    MaintenanceDef {
        id: "hibernation-off",
        pack: FreeSpace,
        label: "Désactiver la mise en veille prolongée",
        description: "Supprime hiberfil.sys (souvent plusieurs Go). Désactive aussi le démarrage rapide.",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 5,
        steps: &[Step::Run(&["powercfg.exe", "/hibernate", "off"])],
    },
    MaintenanceDef {
        id: "hibernation-on",
        pack: FreeSpace,
        label: "Réactiver la mise en veille prolongée",
        description: "Recrée hiberfil.sys et rétablit le démarrage rapide.",
        requires_admin: true,
        requires_restart: false,
        estimated_seconds: 5,
        steps: &[Step::Run(&["powercfg.exe", "/hibernate", "on"])],
    },
    MaintenanceDef {
        id: "explorer-restart",
        pack: Personalize,
        label: "Redémarrer l'Explorateur",
        description: "Applique immédiatement les réglages de la barre des tâches et de l'Explorateur.",
        requires_admin: false,
        requires_restart: false,
        estimated_seconds: 3,
        steps: &[
            Step::Run(&["taskkill.exe", "/f", "/im", "explorer.exe"]),
            Step::Launch(&["explorer.exe"]),
        ],
    },
];

pub fn catalog() -> Vec<MaintenanceDescriptor> {
    ACTIONS
        .iter()
        .map(|action| MaintenanceDescriptor {
            id: action.id.to_string(),
            pack: action.pack,
            label: action.label.to_string(),
            description: action.description.to_string(),
            requires_admin: action.requires_admin,
            requires_restart: action.requires_restart,
            estimated_seconds: action.estimated_seconds,
        })
        .collect()
}

pub fn run(action_id: &str) -> Result<MaintenanceOutcome, DomainError> {
    let action = ACTIONS
        .iter()
        .find(|action| action.id == action_id)
        .ok_or_else(|| DomainError::UnknownItem {
            id: action_id.to_string(),
        })?;
    let started = Instant::now();

    let (exit_code, output) = if action.requires_admin {
        let lines: Vec<String> = action
            .steps
            .iter()
            .map(|step| match step {
                Step::Run(argv) => cmd_line(argv),
                Step::Launch(argv) => format!("start \"\" {}", cmd_line(argv)),
            })
            .collect();
        let result = run_elevated(action.label, &lines)?;
        (result.exit_code, result.output)
    } else {
        run_direct(action.steps)?
    };

    Ok(MaintenanceOutcome {
        id: action.id.to_string(),
        success: exit_code == Some(0),
        exit_code,
        output: truncate_output(&output),
        duration_ms: elapsed_ms(started),
    })
}

fn run_direct(steps: &[Step]) -> Result<(Option<i32>, String), DomainError> {
    let mut output = String::new();
    let mut exit_code = Some(0);
    for step in steps {
        match step {
            Step::Run(argv) => {
                let result = run_hidden(argv[0], &argv[1..])?;
                output.push_str(&result.output);
                if !result.success() {
                    exit_code = result.exit_code;
                }
            }
            Step::Launch(argv) => spawn_detached(argv[0], &argv[1..])?,
        }
    }
    Ok((exit_code, output))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn identifiers_are_unique_and_every_action_has_steps() {
        let ids: HashSet<&str> = ACTIONS.iter().map(|action| action.id).collect();
        assert_eq!(ids.len(), ACTIONS.len());
        assert!(ACTIONS.iter().all(|action| !action.steps.is_empty()));
    }

    #[test]
    fn unknown_actions_are_refused() {
        assert!(matches!(
            run("format-c"),
            Err(DomainError::UnknownItem { .. })
        ));
    }

    #[test]
    fn direct_steps_capture_output_and_exit_code() {
        let (exit_code, output) =
            run_direct(&[Step::Run(&["cmd.exe", "/d", "/c", "echo wg-ok"])]).unwrap();
        assert_eq!(exit_code, Some(0));
        assert!(output.contains("wg-ok"));
    }
}
