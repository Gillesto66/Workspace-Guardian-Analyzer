//! Couche application : Use Cases orchestrant le domaine via ses ports. Ne dépend d'aucun crate d'I/O
//! concret (`ignore`, `trash`, `rusqlite`...) — seulement de `wg-domain` (docs/02-architecture.md §3).

pub mod errors;
pub mod use_cases;
