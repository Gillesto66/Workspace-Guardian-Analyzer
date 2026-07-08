//! Détection macOS : best-effort minimal. Une détection complète (réseau via `getmntinfo`, rotatif via
//! IOKit/`diskutil info`) est documentée comme amélioration future ; à défaut, on suppose un SSD — choix
//! explicitement permis par docs/01-risques-cas-limites.md §6/§9 ("à défaut supposer SSD").

use std::path::Path;

use super::MountKind;

pub fn detect_mount_kind(_path: &Path) -> MountKind {
    MountKind::Ssd
}
