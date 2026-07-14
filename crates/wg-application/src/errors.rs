//! `wg-application` utilise `anyhow` aux frontières (docs/04-modele-donnees.md §11) : l'ergonomie de
//! propagation prime ici sur l'exhaustivité typée, réservée au domaine (`DomainError`).

pub type ApplicationError = anyhow::Error;
pub type ApplicationResult<T> = anyhow::Result<T>;
