//! Mise en correspondance résidus/applications installées (V3 System Plus, docs/adr/0015). Logique pure :
//! ne fait jamais d'I/O, consomme uniquement ce que l'adaptateur d'infrastructure a déjà énuméré
//! (`SystemResidueDetectorPort`) — même principe que `rules_engine::match_directory`.

use crate::entities::{CandidateKind, CandidateOrigin, CleanupCandidate, CleanupCategory};
use crate::ports::{InstalledApplication, ResidueCandidateFolder};
use crate::services::rules_engine::touches_denylisted_component;
use crate::value_objects::{CandidateId, Confidence, RiskLevel};

/// Vrai si `display_name` (nom d'application installée) et `folder_name` (nom d'un dossier candidat)
/// désignent probablement la même application — comparaison insensible à la casse et aux espaces de bord
/// uniquement (mission V3 §9 : jamais une heuristique de nom approximative au-delà de cette normalisation
/// minimale, pour ne jamais masquer un résidu réel derrière un faux positif de correspondance trop large).
fn names_match(display_name: &str, folder_name: &str) -> bool {
    display_name.trim().eq_ignore_ascii_case(folder_name.trim())
}

fn has_matching_installed_application(
    folder_name: &str,
    installed_apps: &[InstalledApplication],
) -> bool {
    installed_apps.iter().any(|app| {
        names_match(&app.display_name, folder_name)
            || app
                .install_location
                .as_ref()
                .and_then(|location| location.file_name())
                .map(|name| names_match(&name.to_string_lossy(), folder_name))
                .unwrap_or(false)
    })
}

/// Croise les dossiers candidats avec les applications installées (mission V3 §9 : "le moteur doit
/// rechercher des preuves avant toute classification"). Un dossier n'est jamais signalé si :
/// - il touche le `HARD_DENYLIST` (défense en profondeur, même garde-fou que le Tier 1) ;
/// - une application installée porte un nom ou un dossier d'installation correspondant.
///
/// Classification volontairement prudente : toujours `ReviewRecommended`, jamais `Safe` — une preuve
/// d'absence d'installation n'est jamais une garantie que les données sont sans valeur pour l'utilisateur
/// (mission V3 §2.B : "jamais prétendre offrir un nettoyage sans risque").
pub fn cross_reference(
    folders: &[ResidueCandidateFolder],
    installed_apps: &[InstalledApplication],
) -> Vec<CleanupCandidate> {
    folders
        .iter()
        .filter(|folder| !touches_denylisted_component(&folder.path))
        .filter_map(|folder| {
            let folder_name = folder.path.file_name()?.to_string_lossy().into_owned();

            if has_matching_installed_application(&folder_name, installed_apps) {
                return None;
            }

            Some(CleanupCandidate {
                id: CandidateId::new(),
                path: folder.path.clone(),
                kind: CandidateKind::Directory,
                size: folder.size,
                origin: CandidateOrigin::SystemResidue {
                    associated_app_name: Some(folder_name.clone()),
                    evidence: format!(
                        "Aucune des {} applications installées recensées ne correspond au nom ou à \
                         l'emplacement d'installation du dossier « {folder_name} »",
                        installed_apps.len()
                    ),
                },
                risk: RiskLevel::ReviewRecommended,
                confidence: Confidence::new(0.6),
                category: CleanupCategory::AppResidue,
                last_modified: folder.last_modified,
                description: format!(
                    "Résidu potentiel : dossier « {folder_name} » sans application installée \
                     correspondante"
                ),
                is_excluded_permanently: false,
                is_favorite: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use super::*;
    use crate::value_objects::FileSize;

    fn folder(path: &str) -> ResidueCandidateFolder {
        ResidueCandidateFolder {
            path: PathBuf::from(path),
            size: FileSize::bytes(1024),
            last_modified: SystemTime::now(),
        }
    }

    #[test]
    fn a_folder_with_no_matching_installed_application_is_flagged_as_review_recommended() {
        let folders = vec![folder("/AppData/Local/GhostApp")];
        let matches = cross_reference(&folders, &[]);

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].risk, RiskLevel::ReviewRecommended);
        assert_eq!(matches[0].category, CleanupCategory::AppResidue);
    }

    #[test]
    fn an_installed_application_matching_by_name_is_never_flagged() {
        let folders = vec![folder("/AppData/Local/RealApp")];
        let installed = vec![InstalledApplication {
            display_name: "RealApp".to_string(),
            install_location: None,
        }];

        assert!(cross_reference(&folders, &installed).is_empty());
    }

    #[test]
    fn an_installed_application_matching_by_install_location_folder_name_is_never_flagged() {
        let folders = vec![folder("/AppData/Local/SomeVendor Tool")];
        let installed = vec![InstalledApplication {
            display_name: "Some Vendor's Tool (build 42)".to_string(),
            install_location: Some(PathBuf::from("C:/Program Files/SomeVendor Tool")),
        }];

        assert!(cross_reference(&folders, &installed).is_empty());
    }

    #[test]
    fn a_folder_touching_the_hard_denylist_is_never_flagged_even_without_any_installed_app() {
        let folders = vec![folder("/AppData/Local/.git")];

        assert!(cross_reference(&folders, &[]).is_empty());
    }

    #[test]
    fn matching_ignores_case_and_edge_whitespace_only() {
        let folders = vec![folder("/AppData/Local/RealApp")];
        let installed = vec![InstalledApplication {
            display_name: "  realapp  ".to_string(),
            install_location: None,
        }];

        assert!(cross_reference(&folders, &installed).is_empty());
    }

    #[test]
    fn matching_is_never_fuzzy_a_partial_substring_is_still_flagged() {
        let folders = vec![folder("/AppData/Local/RealApp")];
        let installed = vec![InstalledApplication {
            display_name: "RealApp Helper".to_string(),
            install_location: None,
        }];

        assert_eq!(cross_reference(&folders, &installed).len(), 1);
    }
}
