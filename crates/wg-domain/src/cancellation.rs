//! Jeton d'annulation propre au domaine.
//!
//! Le domaine ne dépend jamais de `tokio-util` : `FileSystemPort::scan` prend un jeton d'annulation dans
//! sa signature (docs/04-modele-donnees.md §7), mais ce type doit rester dépourvu de toute dépendance
//! I/O. `CancellationToken` est une primitive minimale (`Arc<AtomicBool>`) suffisante pour propager une
//! demande d'arrêt à travers les tâches Tokio/Rayon de l'infrastructure, avec une granularité de
//! vérification sous la barre des 200 ms exigée par docs/01-risques-cas-limites.md §7.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// Signale l'annulation à tous les clones de ce jeton.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_visible_on_clones() {
        let token = CancellationToken::new();
        let clone = token.clone();

        assert!(!token.is_cancelled());
        clone.cancel();
        assert!(token.is_cancelled());
    }
}
