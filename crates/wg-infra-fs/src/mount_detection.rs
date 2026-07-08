//! Détection de montage réseau / disque rotatif (docs/01-risques-cas-limites.md §3/§6,
//! docs/02-architecture.md §4.2) : réduction automatique du parallélisme pour éviter de saturer un
//! lien réseau ou de dégrader un disque mécanique par sur-parallélisation. Best-effort par nature — un
//! échec de détection retombe sur `Unknown` (traité comme SSD par défaut, jamais bloquant).

use std::path::Path;

#[cfg(target_os = "windows")]
#[path = "platform/windows.rs"]
mod platform;

#[cfg(target_os = "linux")]
#[path = "platform/linux.rs"]
mod platform;

#[cfg(target_os = "macos")]
#[path = "platform/macos.rs"]
mod platform;

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
#[path = "platform/fallback.rs"]
mod platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MountKind {
    Ssd,
    Rotational,
    Network,
    Unknown,
}

pub fn detect_mount_kind(path: &Path) -> MountKind {
    platform::detect_mount_kind(path)
}
