//! Détection Linux : lecture de `/proc/mounts` (type de système de fichiers réseau : nfs/cifs/smbfs) et
//! de `/sys/block/<dev>/queue/rotational` (disque mécanique) — docs/01-risques-cas-limites.md §9.

use std::path::Path;

use super::MountKind;

const NETWORK_FS_TYPES: &[&str] = &["nfs", "nfs4", "cifs", "smbfs", "smb3"];

pub fn detect_mount_kind(path: &Path) -> MountKind {
    let Ok(canonical) = std::fs::canonicalize(path) else {
        return MountKind::Unknown;
    };

    let Ok(mounts) = std::fs::read_to_string("/proc/mounts") else {
        return MountKind::Unknown;
    };

    let mut best_match: Option<(&str, &str)> = None;
    for line in mounts.lines() {
        let mut fields = line.split_whitespace();
        let (Some(_device), Some(mount_point), Some(fs_type)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };

        if canonical.starts_with(mount_point) {
            let is_better = best_match.is_none_or(|(current, _)| mount_point.len() > current.len());
            if is_better {
                best_match = Some((mount_point, fs_type));
            }
        }
    }

    match best_match {
        Some((_, fs_type)) if NETWORK_FS_TYPES.contains(&fs_type) => MountKind::Network,
        Some((mount_point, _)) => {
            rotational_from_sys_block(mount_point).unwrap_or(MountKind::Unknown)
        }
        None => MountKind::Unknown,
    }
}

fn rotational_from_sys_block(_mount_point: &str) -> Option<MountKind> {
    // Résoudre le périphérique bloc exact depuis un point de montage nécessite de parcourir
    // /sys/class/block et de comparer les numéros majeur/mineur (`stat` sur le point de montage) —
    // au-delà du best-effort raisonnable ici. Ce cas retombe sur `Unknown`, jamais bloquant pour le
    // scan (docs/01 §6 : une détection manquée dégrade la réduction de parallélisme, pas la sécurité).
    None
}
