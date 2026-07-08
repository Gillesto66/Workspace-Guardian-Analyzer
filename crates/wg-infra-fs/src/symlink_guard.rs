//! Classification des erreurs du walker (docs/01-risques-cas-limites.md §1) : la crate `ignore` détecte
//! déjà nativement les cycles de liens symboliques quand `follow_links(true)` est actif (elle
//! s'appuie sur l'identité physique du fichier en interne) — inutile de réimplémenter cette détection.
//! Ce module se contente de traduire une erreur de parcours en `ScanWarning` du domaine.

use std::path::PathBuf;

use wg_domain::events::ScanWarning;

pub fn classify_walk_error(error: &ignore::Error) -> ScanWarning {
    if let Some((ancestor, _child)) = find_loop(error) {
        return ScanWarning::SymlinkCycleDetected { path: ancestor };
    }

    let path = find_path(error).unwrap_or_else(|| PathBuf::from("<chemin inconnu>"));

    if let Some(io_error) = error.io_error() {
        if io_error.kind() == std::io::ErrorKind::PermissionDenied {
            return ScanWarning::PermissionDenied { path };
        }
    }

    ScanWarning::IoError {
        path,
        message: error.to_string(),
    }
}

fn find_path(error: &ignore::Error) -> Option<PathBuf> {
    match error {
        ignore::Error::WithPath { path, .. } => Some(path.clone()),
        ignore::Error::WithLineNumber { err, .. } => find_path(err),
        ignore::Error::WithDepth { err, .. } => find_path(err),
        ignore::Error::Loop { child, .. } => Some(child.clone()),
        ignore::Error::Partial(errors) => errors.first().and_then(find_path),
        _ => None,
    }
}

fn find_loop(error: &ignore::Error) -> Option<(PathBuf, PathBuf)> {
    match error {
        ignore::Error::Loop { ancestor, child } => Some((ancestor.clone(), child.clone())),
        ignore::Error::WithPath { err, .. } => find_loop(err),
        ignore::Error::WithLineNumber { err, .. } => find_loop(err),
        ignore::Error::WithDepth { err, .. } => find_loop(err),
        ignore::Error::Partial(errors) => errors.first().and_then(find_loop),
        _ => None,
    }
}
