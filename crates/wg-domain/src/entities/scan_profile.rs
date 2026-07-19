use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::entities::ScanOptions;

/// Jeu nommé et réutilisable d'options de scan + racines favorites (docs/09-roadmap-v2.md Phase 10),
/// persisté via une extension additive de `AppConfig` — même pattern que `favorites` (Phase 6). Exemple :
/// "Monorepo backend" (suit les symlinks, exclut `vendor/`) vs. "Poste perso" (réglages par défaut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanProfile {
    pub name: String,
    pub roots: Vec<PathBuf>,
    pub options: ScanOptions,
}
