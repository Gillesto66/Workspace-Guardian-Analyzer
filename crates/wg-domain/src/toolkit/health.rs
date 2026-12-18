//! "Vérifier l'état de mon PC" : évaluation pure d'un [`SystemSnapshot`] en contrôles notés et en un
//! score global sur 100.
//!
//! Pourquoi un score par pénalités plutôt qu'une moyenne pondérée : l'utilisateur doit pouvoir relier
//! chaque point perdu à un contrôle précis et à l'action qui le corrige. Une pénalité fixe par contrôle
//! (avertissement / critique) rend le score explicable ("−20 : disque système presque plein") et stable
//! d'une exécution à l'autre, ce qu'une moyenne de métriques continues (CPU instantané…) ne garantit pas.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::toolkit::actions::ActionPack;
use crate::toolkit::system::SystemSnapshot;

const WARNING_PENALTY: u8 = 8;
const CRITICAL_PENALTY: u8 = 20;

const DISK_FREE_CRITICAL_PERCENT: u8 = 10;
const DISK_FREE_WARNING_PERCENT: u8 = 20;
const MEMORY_CRITICAL_PERCENT: u8 = 90;
const MEMORY_WARNING_PERCENT: u8 = 80;
const UPTIME_WARNING_SECONDS: u64 = 7 * 24 * 3600;
const STARTUP_WARNING_COUNT: usize = 10;
const STARTUP_CRITICAL_COUNT: usize = 20;
const RECLAIMABLE_WARNING_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const RECLAIMABLE_CRITICAL_BYTES: u64 = 10 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthStatus {
    Good,
    Unknown,
    Warning,
    Critical,
}

impl HealthStatus {
    fn penalty(self) -> u8 {
        match self {
            HealthStatus::Good | HealthStatus::Unknown => 0,
            HealthStatus::Warning => WARNING_PENALTY,
            HealthStatus::Critical => CRITICAL_PENALTY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthCheckId {
    SystemDiskSpace,
    MemoryPressure,
    Uptime,
    StartupLoad,
    ReclaimableSpace,
    Antivirus,
    Firewall,
    PendingReboot,
}

/// Mesure brute affichée à côté du verdict — typée pour que chaque présentation (CLI, UI, HTML) formate
/// elle-même l'unité dans sa langue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum HealthMeasure {
    Percent(u8),
    Bytes(u64),
    Seconds(u64),
    Count(u64),
    Enabled(bool),
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthCheck {
    pub id: HealthCheckId,
    pub status: HealthStatus,
    pub measure: HealthMeasure,
    /// Pack qui corrige ce contrôle quand il n'est pas au vert.
    pub fix_pack: Option<ActionPack>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthGrade {
    Excellent,
    Good,
    Fair,
    Poor,
}

impl HealthGrade {
    pub fn from_score(score: u8) -> HealthGrade {
        match score {
            90..=u8::MAX => HealthGrade::Excellent,
            75..=89 => HealthGrade::Good,
            55..=74 => HealthGrade::Fair,
            _ => HealthGrade::Poor,
        }
    }
}

/// Signaux complémentaires collectés par d'autres ports que `SystemInfoPort`. `None` = collecte
/// impossible (plateforme non prise en charge, accès refusé) : le contrôle passe en `Unknown`, jamais en
/// échec.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HealthSignals {
    pub startup_enabled_count: Option<usize>,
    pub reclaimable_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthReport {
    pub generated_at: DateTime<Utc>,
    pub score: u8,
    pub grade: HealthGrade,
    pub checks: Vec<HealthCheck>,
    /// Packs à proposer, calculés une fois par [`evaluate_health`] (voir [`HealthReport::recommended_packs`])
    /// pour que chaque présentation (CLI, desktop, HTML) affiche exactement la même liste.
    #[serde(default)]
    pub recommendations: Vec<PackRecommendation>,
    pub snapshot: SystemSnapshot,
}

impl HealthReport {
    /// Contrôles à corriger, du plus grave au moins grave.
    pub fn issues(&self) -> Vec<&HealthCheck> {
        let mut issues: Vec<&HealthCheck> = self
            .checks
            .iter()
            .filter(|check| check.status >= HealthStatus::Warning)
            .collect();
        issues.sort_by(|left, right| right.status.cmp(&left.status));
        issues
    }

    /// Packs à proposer, une seule fois chacun, du plus urgent au moins urgent, avec les contrôles qu'ils
    /// corrigent ("Libérer de l'espace" répond à la fois au disque plein et à l'espace récupérable).
    pub fn recommended_packs(&self) -> Vec<PackRecommendation> {
        let mut recommendations: Vec<PackRecommendation> = Vec::new();
        for check in self.issues() {
            let Some(pack) = check.fix_pack else {
                continue;
            };
            match recommendations.iter_mut().find(|reco| reco.pack == pack) {
                Some(reco) => reco.checks.push(check.id),
                None => recommendations.push(PackRecommendation {
                    pack,
                    severity: check.status,
                    checks: vec![check.id],
                }),
            }
        }
        recommendations
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackRecommendation {
    pub pack: ActionPack,
    pub severity: HealthStatus,
    pub checks: Vec<HealthCheckId>,
}

pub fn evaluate_health(
    snapshot: SystemSnapshot,
    signals: HealthSignals,
    generated_at: DateTime<Utc>,
) -> HealthReport {
    let checks = vec![
        disk_check(&snapshot),
        memory_check(&snapshot),
        uptime_check(&snapshot),
        startup_check(signals.startup_enabled_count),
        reclaimable_check(signals.reclaimable_bytes),
        flag_check(
            HealthCheckId::Antivirus,
            snapshot.security.antivirus_enabled,
            true,
            HealthStatus::Critical,
            Some(ActionPack::Repair),
        ),
        flag_check(
            HealthCheckId::Firewall,
            snapshot.security.firewall_enabled,
            true,
            HealthStatus::Warning,
            Some(ActionPack::Repair),
        ),
        flag_check(
            HealthCheckId::PendingReboot,
            snapshot.security.pending_reboot,
            false,
            HealthStatus::Warning,
            None,
        ),
    ];

    let penalty: u32 = checks
        .iter()
        .map(|check| u32::from(check.status.penalty()))
        .sum();
    let score = u8::try_from(100_u32.saturating_sub(penalty)).unwrap_or(0);

    let mut report = HealthReport {
        generated_at,
        score,
        grade: HealthGrade::from_score(score),
        checks,
        recommendations: Vec::new(),
        snapshot,
    };
    report.recommendations = report.recommended_packs();
    report
}

fn disk_check(snapshot: &SystemSnapshot) -> HealthCheck {
    let Some(disk) = snapshot.system_disk() else {
        return unknown(HealthCheckId::SystemDiskSpace, Some(ActionPack::FreeSpace));
    };
    let free = disk.free_percent();
    let status = if free < DISK_FREE_CRITICAL_PERCENT {
        HealthStatus::Critical
    } else if free < DISK_FREE_WARNING_PERCENT {
        HealthStatus::Warning
    } else {
        HealthStatus::Good
    };
    HealthCheck {
        id: HealthCheckId::SystemDiskSpace,
        status,
        measure: HealthMeasure::Percent(free),
        fix_pack: Some(ActionPack::FreeSpace),
    }
}

fn memory_check(snapshot: &SystemSnapshot) -> HealthCheck {
    if snapshot.memory_total_bytes == 0 {
        return unknown(HealthCheckId::MemoryPressure, Some(ActionPack::FreeMemory));
    }
    let used = snapshot.memory_used_percent();
    let status = if used >= MEMORY_CRITICAL_PERCENT {
        HealthStatus::Critical
    } else if used >= MEMORY_WARNING_PERCENT {
        HealthStatus::Warning
    } else {
        HealthStatus::Good
    };
    HealthCheck {
        id: HealthCheckId::MemoryPressure,
        status,
        measure: HealthMeasure::Percent(used),
        fix_pack: Some(ActionPack::FreeMemory),
    }
}

fn uptime_check(snapshot: &SystemSnapshot) -> HealthCheck {
    let status = if snapshot.uptime_seconds >= UPTIME_WARNING_SECONDS {
        HealthStatus::Warning
    } else {
        HealthStatus::Good
    };
    HealthCheck {
        id: HealthCheckId::Uptime,
        status,
        measure: HealthMeasure::Seconds(snapshot.uptime_seconds),
        fix_pack: None,
    }
}

fn startup_check(count: Option<usize>) -> HealthCheck {
    let Some(count) = count else {
        return unknown(HealthCheckId::StartupLoad, Some(ActionPack::SpeedUp));
    };
    let status = if count >= STARTUP_CRITICAL_COUNT {
        HealthStatus::Critical
    } else if count >= STARTUP_WARNING_COUNT {
        HealthStatus::Warning
    } else {
        HealthStatus::Good
    };
    HealthCheck {
        id: HealthCheckId::StartupLoad,
        status,
        measure: HealthMeasure::Count(u64::try_from(count).unwrap_or(u64::MAX)),
        fix_pack: Some(ActionPack::SpeedUp),
    }
}

fn reclaimable_check(bytes: Option<u64>) -> HealthCheck {
    let Some(bytes) = bytes else {
        return unknown(HealthCheckId::ReclaimableSpace, Some(ActionPack::FreeSpace));
    };
    let status = if bytes >= RECLAIMABLE_CRITICAL_BYTES {
        HealthStatus::Critical
    } else if bytes >= RECLAIMABLE_WARNING_BYTES {
        HealthStatus::Warning
    } else {
        HealthStatus::Good
    };
    HealthCheck {
        id: HealthCheckId::ReclaimableSpace,
        status,
        measure: HealthMeasure::Bytes(bytes),
        fix_pack: Some(ActionPack::FreeSpace),
    }
}

fn flag_check(
    id: HealthCheckId,
    value: Option<bool>,
    expected: bool,
    failure: HealthStatus,
    fix_pack: Option<ActionPack>,
) -> HealthCheck {
    match value {
        Some(actual) => HealthCheck {
            id,
            status: if actual == expected {
                HealthStatus::Good
            } else {
                failure
            },
            measure: HealthMeasure::Enabled(actual),
            fix_pack,
        },
        None => unknown(id, fix_pack),
    }
}

fn unknown(id: HealthCheckId, fix_pack: Option<ActionPack>) -> HealthCheck {
    HealthCheck {
        id,
        status: HealthStatus::Unknown,
        measure: HealthMeasure::Unavailable,
        fix_pack,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolkit::system::{DiskUsage, SecurityStatus};

    const GIB: u64 = 1024 * 1024 * 1024;

    fn healthy_snapshot() -> SystemSnapshot {
        SystemSnapshot {
            os_name: "Windows".to_string(),
            os_version: "11".to_string(),
            hostname: "poste".to_string(),
            cpu_brand: "CPU".to_string(),
            cpu_cores: 8,
            cpu_usage_percent: 12.0,
            memory_total_bytes: 16 * GIB,
            memory_used_bytes: 6 * GIB,
            uptime_seconds: 3600,
            disks: vec![DiskUsage {
                mount_point: "C:\\".to_string(),
                label: "OS".to_string(),
                total_bytes: 500 * GIB,
                available_bytes: 200 * GIB,
                is_system: true,
            }],
            security: SecurityStatus {
                antivirus_enabled: Some(true),
                firewall_enabled: Some(true),
                pending_reboot: Some(false),
            },
        }
    }

    fn healthy_signals() -> HealthSignals {
        HealthSignals {
            startup_enabled_count: Some(4),
            reclaimable_bytes: Some(GIB / 2),
        }
    }

    #[test]
    fn a_healthy_machine_scores_100() {
        let report = evaluate_health(healthy_snapshot(), healthy_signals(), Utc::now());
        assert_eq!(report.score, 100);
        assert_eq!(report.grade, HealthGrade::Excellent);
        assert!(report.issues().is_empty());
    }

    #[test]
    fn a_nearly_full_system_disk_is_critical_and_points_to_free_space() {
        let mut snapshot = healthy_snapshot();
        snapshot.disks[0].available_bytes = 20 * GIB;
        let report = evaluate_health(snapshot, healthy_signals(), Utc::now());
        let disk = &report.checks[0];
        assert_eq!(disk.status, HealthStatus::Critical);
        assert_eq!(disk.fix_pack, Some(ActionPack::FreeSpace));
        assert_eq!(report.score, 100 - CRITICAL_PENALTY);
    }

    #[test]
    fn missing_signals_are_unknown_and_never_penalised() {
        let mut snapshot = healthy_snapshot();
        snapshot.security = SecurityStatus::default();
        let report = evaluate_health(snapshot, HealthSignals::default(), Utc::now());
        assert_eq!(report.score, 100);
        assert!(report
            .checks
            .iter()
            .any(|check| check.status == HealthStatus::Unknown));
    }

    #[test]
    fn issues_are_sorted_from_most_to_least_severe() {
        let mut snapshot = healthy_snapshot();
        snapshot.uptime_seconds = UPTIME_WARNING_SECONDS;
        snapshot.security.antivirus_enabled = Some(false);
        let report = evaluate_health(snapshot, healthy_signals(), Utc::now());
        let statuses: Vec<HealthStatus> =
            report.issues().iter().map(|check| check.status).collect();
        assert_eq!(
            statuses,
            vec![HealthStatus::Critical, HealthStatus::Warning]
        );
    }

    #[test]
    fn a_pack_fixing_several_checks_is_recommended_once() {
        let mut snapshot = healthy_snapshot();
        snapshot.disks[0].available_bytes = 0;
        let signals = HealthSignals {
            startup_enabled_count: Some(1),
            reclaimable_bytes: Some(100 * GIB),
        };
        let report = evaluate_health(snapshot, signals, Utc::now());
        let packs = report.recommended_packs();
        assert_eq!(packs.len(), 1);
        assert_eq!(packs[0].pack, ActionPack::FreeSpace);
        assert_eq!(packs[0].checks.len(), 2);
    }

    #[test]
    fn score_saturates_at_zero() {
        let mut snapshot = healthy_snapshot();
        snapshot.disks[0].available_bytes = 0;
        snapshot.memory_used_bytes = snapshot.memory_total_bytes;
        snapshot.uptime_seconds = u64::MAX;
        snapshot.security = SecurityStatus {
            antivirus_enabled: Some(false),
            firewall_enabled: Some(false),
            pending_reboot: Some(true),
        };
        let signals = HealthSignals {
            startup_enabled_count: Some(50),
            reclaimable_bytes: Some(100 * GIB),
        };
        let report = evaluate_health(snapshot, signals, Utc::now());
        assert_eq!(report.grade, HealthGrade::Poor);
        assert!(report.score < 55);
    }

    #[test]
    fn grade_boundaries() {
        assert_eq!(HealthGrade::from_score(90), HealthGrade::Excellent);
        assert_eq!(HealthGrade::from_score(75), HealthGrade::Good);
        assert_eq!(HealthGrade::from_score(55), HealthGrade::Fair);
        assert_eq!(HealthGrade::from_score(54), HealthGrade::Poor);
    }
}
