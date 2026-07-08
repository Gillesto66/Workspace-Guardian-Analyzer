//! Erreurs typées et exhaustives du domaine (voir docs/04-modele-donnees.md §11).
//!
//! `wg-domain` utilise `thiserror`, jamais `anyhow` : le domaine doit pouvoir distinguer précisément
//! `PermissionDenied` de `PathNotFound` pour piloter son comportement (docs/01-risques-cas-limites.md).
//! La conversion vers `anyhow::Error` aux frontières (`wg-application`, `wg-cli`) est automatique via
//! `?`/`From`, sans que `wg-domain` ait besoin de connaître `anyhow`.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("accès refusé : {path}")]
    PermissionDenied { path: PathBuf },

    #[error("chemin introuvable : {path}")]
    PathNotFound { path: PathBuf },

    #[error("erreur d'entrée/sortie sur {path} : {message}")]
    Io { path: PathBuf, message: String },

    #[error("règle invalide : {message}")]
    InvalidRule { message: String },

    #[error("validation de schéma échouée : {message}")]
    SchemaValidation { message: String },

    #[error("opération annulée")]
    Cancelled,

    #[error("corbeille indisponible pour : {path}")]
    TrashUnavailable { path: PathBuf },

    #[error("erreur inattendue : {0}")]
    Unexpected(String),
}
