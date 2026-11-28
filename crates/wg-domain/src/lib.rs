//! Cœur métier de Workspace Guardian.
//!
//! Cette crate ne dépend jamais de `tokio`, `rayon`, `ignore`, `anyhow`, ni d'aucune I/O directe
//! (`std::fs`, `std::net`, ...). Tout accès au système de fichiers transite par les ports définis dans
//! [`ports`], implémentés par les crates `wg-infra-*`/`wg-testkit` — voir docs/02-architecture.md §4.6.

pub mod cancellation;
pub mod entities;
pub mod errors;
pub mod events;
pub mod ports;
pub mod rules;
pub mod services;
pub mod toolkit;
pub mod value_objects;

pub use cancellation::CancellationToken;
pub use errors::DomainError;
