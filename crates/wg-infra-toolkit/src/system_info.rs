//! Adaptateur `SystemInfoPort` : CPU, mémoire, disques via `sysinfo` (multiplateforme), indicateurs de
//! sécurité via la couche `platform` (Windows : Centre de sécurité, pare-feu, redémarrage en attente).

use std::path::Path;

use async_trait::async_trait;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};
use wg_domain::errors::DomainError;
use wg_domain::ports::SystemInfoPort;
use wg_domain::toolkit::system::{DiskUsage, SystemSnapshot};

use crate::platform;

pub struct NativeSystemInfo;

#[async_trait]
impl SystemInfoPort for NativeSystemInfo {
    async fn snapshot(&self) -> Result<SystemSnapshot, DomainError> {
        // La sécurité (appel PowerShell, ~1 s) et la mesure CPU (deux échantillons espacés) sont lentes et
        // indépendantes : elles tournent en parallèle sur le pool bloquant.
        let security = tokio::task::spawn_blocking(platform::security_status);
        let hardware = tokio::task::spawn_blocking(hardware_snapshot);
        let (security, hardware) = tokio::join!(security, hardware);
        let mut snapshot = hardware.map_err(|error| DomainError::Unexpected(error.to_string()))?;
        snapshot.security = security.unwrap_or_default();
        Ok(snapshot)
    }
}

fn hardware_snapshot() -> SystemSnapshot {
    let mut system = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything()),
    );
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_usage();

    let cpu_brand = system
        .cpus()
        .first()
        .map(|cpu| cpu.brand().trim().to_string())
        .unwrap_or_default();

    SystemSnapshot {
        os_name: System::long_os_version()
            .or_else(System::name)
            .unwrap_or_default(),
        os_version: System::os_version().unwrap_or_default(),
        hostname: System::host_name().unwrap_or_default(),
        cpu_brand,
        cpu_cores: system.cpus().len(),
        cpu_usage_percent: system.global_cpu_usage(),
        memory_total_bytes: system.total_memory(),
        memory_used_bytes: system.used_memory(),
        uptime_seconds: System::uptime(),
        disks: disks(),
        security: Default::default(),
    }
}

fn disks() -> Vec<DiskUsage> {
    let system_root = platform::system_root();
    let mut disks: Vec<DiskUsage> = Disks::new_with_refreshed_list()
        .list()
        .iter()
        .filter(|disk| disk.total_space() > 0)
        .map(|disk| {
            let mount_point = disk.mount_point();
            DiskUsage {
                mount_point: mount_point.to_string_lossy().into_owned(),
                label: disk.name().to_string_lossy().into_owned(),
                total_bytes: disk.total_space(),
                available_bytes: disk.available_space(),
                is_system: is_same_volume(mount_point, &system_root),
            }
        })
        .collect();
    disks.sort_by(|left, right| right.is_system.cmp(&left.is_system));
    disks.dedup_by(|left, right| left.mount_point == right.mount_point);
    disks
}

fn is_same_volume(mount_point: &Path, system_root: &Path) -> bool {
    let normalize = |path: &Path| {
        path.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
    };
    normalize(mount_point) == normalize(system_root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_comparison_ignores_case_and_trailing_separators() {
        assert!(is_same_volume(Path::new("C:\\"), Path::new("c:")));
        assert!(!is_same_volume(Path::new("D:\\"), Path::new("C:\\")));
    }

    #[test]
    fn hardware_snapshot_reports_memory_and_cores() {
        let snapshot = hardware_snapshot();
        assert!(snapshot.memory_total_bytes > 0);
        assert!(snapshot.cpu_cores > 0);
    }
}
