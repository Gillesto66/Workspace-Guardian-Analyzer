//! Plateforme non reconnue : aucune détection, comportement neutre (`Unknown`, jamais bloquant).

use std::path::Path;

use super::MountKind;

pub fn detect_mount_kind(_path: &Path) -> MountKind {
    MountKind::Unknown
}
