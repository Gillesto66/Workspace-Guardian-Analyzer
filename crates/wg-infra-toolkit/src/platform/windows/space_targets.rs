//! Cibles d'espace propres à Windows et corbeille (API Shell native).

use std::path::PathBuf;

use wg_domain::errors::DomainError;
use wg_domain::toolkit::space::SpaceCategory;
use windows_sys::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
    SHERB_NOSOUND, SHQUERYRBINFO,
};

use super::elevation::run_elevated;
use super::powershell;
use crate::space::{Content, TargetKind, TargetSpec, Totals};

fn env_path(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from)
}

pub fn space_targets() -> Vec<TargetSpec> {
    let local = env_path("LOCALAPPDATA").unwrap_or_default();
    let windir = env_path("WINDIR").unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    let program_data = env_path("PROGRAMDATA").unwrap_or_else(|| PathBuf::from("C:\\ProgramData"));
    let browser_roots = || {
        let mut roots = Vec::new();
        for profile_root in [
            local.join("Microsoft\\Edge\\User Data"),
            local.join("Google\\Chrome\\User Data"),
            local.join("BraveSoftware\\Brave-Browser\\User Data"),
        ] {
            for profile in browser_profiles(&profile_root) {
                roots.push(profile.join("Cache"));
                roots.push(profile.join("Code Cache"));
                roots.push(profile.join("GPUCache"));
            }
        }
        for profile in browser_profiles(&local.join("Mozilla\\Firefox\\Profiles")) {
            roots.push(profile.join("cache2"));
        }
        roots
    };

    vec![
        TargetSpec::folders(
            "user-temp",
            SpaceCategory::TemporaryFiles,
            "Fichiers temporaires",
            "Fichiers laissés par les installeurs et les applications dans votre dossier Temp.",
            vec![std::env::temp_dir()],
        ),
        TargetSpec::folders(
            "thumbnail-cache",
            SpaceCategory::SystemCache,
            "Miniatures de l'Explorateur",
            "Aperçus d'images et icônes, régénérés automatiquement à l'affichage.",
            vec![local.join("Microsoft\\Windows\\Explorer")],
        )
        .only_files_with_prefixes(&["thumbcache_", "iconcache_"]),
        TargetSpec::folders(
            "crash-dumps",
            SpaceCategory::SystemCache,
            "Rapports de plantage",
            "Vidages mémoire d'applications plantées, utiles seulement à leurs développeurs.",
            vec![local.join("CrashDumps")],
        ),
        TargetSpec {
            id: "recycle-bin",
            category: SpaceCategory::RecycleBin,
            label: "Corbeille",
            description: "Fichiers que vous avez supprimés. Vider la corbeille les efface définitivement.",
            requires_admin: false,
            risk: wg_domain::value_objects::RiskLevel::ReviewRecommended,
            kind: TargetKind::RecycleBin,
            paused_service: None,
        },
        TargetSpec::folders(
            "browser-cache",
            SpaceCategory::BrowserCache,
            "Cache des navigateurs",
            "Pages et images mises en cache par Edge, Chrome, Brave et Firefox. Vos mots de passe et cookies ne sont pas touchés.",
            browser_roots(),
        )
        .review(),
        TargetSpec::folders(
            "windows-temp",
            SpaceCategory::TemporaryFiles,
            "Fichiers temporaires de Windows",
            "Dossier Temp du système, alimenté par les services et les mises à jour.",
            vec![windir.join("Temp")],
        )
        .admin(),
        TargetSpec::folders(
            "windows-update-cache",
            SpaceCategory::SystemCache,
            "Téléchargements Windows Update",
            "Mises à jour déjà installées. Windows Update est mis en pause pendant le vidage.",
            vec![windir.join("SoftwareDistribution\\Download")],
        )
        .admin()
        .pausing("wuauserv"),
        TargetSpec::folders(
            "delivery-optimization",
            SpaceCategory::SystemCache,
            "Cache d'optimisation de distribution",
            "Copies de mises à jour partagées avec d'autres PC.",
            vec![windir.join(
                "ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache",
            )],
        )
        .admin()
        .pausing("DoSvc"),
        TargetSpec::folders(
            "error-reports",
            SpaceCategory::SystemCache,
            "Rapports d'erreurs Windows",
            "Rapports d'erreurs archivés ou en attente d'envoi.",
            vec![
                program_data.join("Microsoft\\Windows\\WER\\ReportArchive"),
                program_data.join("Microsoft\\Windows\\WER\\ReportQueue"),
            ],
        )
        .admin(),
    ]
}

fn browser_profiles(root: &std::path::Path) -> Vec<PathBuf> {
    std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|path| path.join("Cache").is_dir() || path.join("cache2").is_dir())
        .collect()
}

pub fn recycle_bin_totals() -> Option<Totals> {
    let mut info = SHQUERYRBINFO {
        cbSize: u32::try_from(std::mem::size_of::<SHQUERYRBINFO>()).ok()?,
        i64Size: 0,
        i64NumItems: 0,
    };
    // SAFETY : `info` est une structure initialisée dont `cbSize` indique la taille ; un pointeur de
    // racine nul demande la somme de toutes les corbeilles.
    let status = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    (status == 0).then(|| Totals {
        bytes: u64::try_from(info.i64Size).unwrap_or(0),
        files: u64::try_from(info.i64NumItems).unwrap_or(0),
    })
}

pub fn empty_recycle_bin() -> Result<(), DomainError> {
    // Corbeille déjà vide : `SHEmptyRecycleBinW` renvoie une erreur, sans conséquence.
    if recycle_bin_totals().is_some_and(|totals| totals.files == 0) {
        return Ok(());
    }
    // SAFETY : fenêtre parente et racine nulles (toutes les corbeilles), drapeaux sans interface.
    let status = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(DomainError::CommandFailed {
            command: "SHEmptyRecycleBinW".to_string(),
            message: format!("HRESULT {status:#x}"),
        })
    }
}

/// Une ligne PowerShell par racine : vider le contenu, jamais la racine elle-même. `exit 0` neutralise
/// les fichiers verrouillés, comptés ensuite par la mesure "après".
fn purge_line(root: &std::path::Path) -> String {
    let script = format!(
        "Get-ChildItem -LiteralPath {} -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue; exit 0",
        powershell::quote(&root.to_string_lossy())
    );
    format!("powershell.exe -NoProfile -NonInteractive -Command \"{script}\"")
}

pub fn purge_elevated(specs: &[&TargetSpec]) -> Result<(), DomainError> {
    let mut lines = Vec::new();
    for spec in specs {
        if let Some(service) = spec.paused_service {
            lines.push(format!("(net stop {service} /y || ver>nul)"));
        }
        if let TargetKind::Folders { roots, content } = &spec.kind {
            if matches!(content, Content::Everything) {
                lines.extend(roots.iter().map(|root| purge_line(root)));
            }
        }
        if let Some(service) = spec.paused_service {
            lines.push(format!("(net start {service} || ver>nul)"));
        }
    }
    let result = run_elevated("libération d'espace", &lines)?;
    if result.success() {
        Ok(())
    } else {
        Err(DomainError::CommandFailed {
            command: "nettoyage élevé".to_string(),
            message: result.output,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recycle_bin_can_be_measured() {
        assert!(recycle_bin_totals().is_some());
    }

    #[test]
    fn purge_lines_quote_paths_for_powershell() {
        let line = purge_line(std::path::Path::new("C:\\Windows\\Temp"));
        assert!(line.contains("-LiteralPath 'C:\\Windows\\Temp'"));
    }
}
