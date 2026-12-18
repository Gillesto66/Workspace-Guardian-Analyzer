//! Boîte à outils PC (V4, docs/12-toolkit-pc.md, docs/adr/0017-toolkit-pc.md).
//!
//! Workspace Guardian reste un *Developer Workspace Analyzer* : ce module ajoute une seconde famille de
//! fonctionnalités — l'entretien du poste de travail lui-même (santé, espace, démarrage, réglages,
//! réparation) — regroupée en *packs d'actions* nommés par l'intention de l'utilisateur ("Vérifier l'état
//! de mon PC", "Libérer de l'espace"…) plutôt que par la technique sous-jacente.
//!
//! Comme le reste du domaine, ce module ne fait aucune I/O : il définit les modèles échangés avec les
//! ports (`crate::ports::toolkit`) et les services purs (évaluation de santé, synthèse d'espace,
//! classement de tailles) testables sans système réel.

pub mod actions;
pub mod directory_size;
pub mod health;
pub mod journal;
pub mod memory;
pub mod space;
pub mod system;
