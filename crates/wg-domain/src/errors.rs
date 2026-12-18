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

    /// Fonctionnalité de la boîte à outils non disponible sur ce système (ex. réglage Windows sous Linux).
    #[error("non pris en charge sur ce système : {feature}")]
    Unsupported { feature: String },

    /// L'utilisateur a refusé l'invite d'élévation (UAC) d'une action administrateur.
    #[error("élévation administrateur refusée pour : {action}")]
    ElevationDenied { action: String },

    /// Identifiant absent du catalogue de l'adaptateur (réglage, cible d'espace, entrée de démarrage…).
    #[error("élément inconnu : {id}")]
    UnknownItem { id: String },

    /// Programme protégé (Windows, antivirus, Workspace Guardian) : aucune action n'est permise.
    #[error("« {name} » est protégée : action refusée")]
    ProtectedItem { name: String },

    #[error("la commande « {command} » a échoué : {message}")]
    CommandFailed { command: String, message: String },

    #[error("erreur inattendue : {0}")]
    Unexpected(String),
}
