//! Instantané en lecture seule de l'état du poste (CPU, mémoire, disques, sécurité). Produit par
//! `SystemInfoPort`, consommé par le service pur [`crate::toolkit::health::evaluate_health`].

use serde::{Deserialize, Serialize};

/// Occupation d'un volume monté.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskUsage {
    pub mount_point: String,
    pub label: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    /// Volume qui héberge le système d'exploitation (ex. `C:\` sous Windows, `/` ailleurs).
    pub is_system: bool,
}

impl DiskUsage {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    /// Pourcentage d'espace libre, arrondi à l'entier inférieur. Un volume de taille nulle (lecteur
    /// optique vide, volume virtuel) est considéré plein plutôt que de provoquer une division par zéro.
    pub fn free_percent(&self) -> u8 {
        if self.total_bytes == 0 {
            return 0;
        }
        let percent = (u128::from(self.available_bytes) * 100) / u128::from(self.total_bytes);
        u8::try_from(percent.min(100)).unwrap_or(100)
    }
}

/// Indicateurs de sécurité. `None` = information indisponible sur cette plateforme ou refusée par l'OS —
/// jamais confondue avec un état désactivé (une absence de preuve n'est pas une preuve d'absence).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityStatus {
    pub antivirus_enabled: Option<bool>,
    pub firewall_enabled: Option<bool>,
    pub pending_reboot: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub os_name: String,
    pub os_version: String,
    pub hostname: String,
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub cpu_usage_percent: f32,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub uptime_seconds: u64,
    pub disks: Vec<DiskUsage>,
    pub security: SecurityStatus,
}

impl SystemSnapshot {
    /// Volume système, ou à défaut le premier volume listé.
    pub fn system_disk(&self) -> Option<&DiskUsage> {
        self.disks
            .iter()
            .find(|disk| disk.is_system)
            .or_else(|| self.disks.first())
    }

    pub fn memory_used_percent(&self) -> u8 {
        if self.memory_total_bytes == 0 {
            return 0;
        }
        let percent =
            (u128::from(self.memory_used_bytes) * 100) / u128::from(self.memory_total_bytes);
        u8::try_from(percent.min(100)).unwrap_or(100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(total: u64, available: u64) -> DiskUsage {
        DiskUsage {
            mount_point: "C:\\".to_string(),
            label: String::new(),
            total_bytes: total,
            available_bytes: available,
            is_system: true,
        }
    }

    #[test]
    fn free_percent_rounds_down() {
        assert_eq!(disk(1000, 199).free_percent(), 19);
    }

    #[test]
    fn empty_volume_is_reported_as_full_not_a_division_by_zero() {
        assert_eq!(disk(0, 0).free_percent(), 0);
    }

    #[test]
    fn used_bytes_never_underflows() {
        assert_eq!(disk(10, 20).used_bytes(), 0);
    }
}
