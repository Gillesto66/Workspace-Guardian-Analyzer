//! « Libérer de la RAM » (docs/adr/0020-liberation-de-ram.md) : modèles échangés avec
//! [`crate::ports::MemoryPort`], politique persistée (autorisations par application) et plan intelligent.

mod planner;
mod protection;

pub use planner::{build_plan, PlanAction, PlanItem, PlanReason, RamPlan};
pub use protection::{protection_for_executable, ProtectionReason};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryUsage {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

impl MemoryUsage {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    pub fn used_percent(&self) -> u8 {
        if self.total_bytes == 0 {
            return 0;
        }
        let percent = u128::from(self.used_bytes()) * 100 / u128::from(self.total_bytes);
        u8::try_from(percent).unwrap_or(100)
    }
}

/// Un processus est identifié par son PID **et** son instant de création : Windows réattribue les PID, et
/// agir sur un PID seul pourrait toucher un autre programme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProcessRef {
    pub pid: u32,
    pub started_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowState {
    /// Application au premier plan.
    Foreground,
    Visible,
    Minimized,
    /// Aucune fenêtre : l'application tourne en arrière-plan.
    None,
}

/// Une application en cours : tous les processus d'un même exécutable, additionnés.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunningApp {
    /// Nom de l'exécutable en minuscules (`chrome.exe`) : stable d'une version à l'autre, contrairement au
    /// chemin complet, donc utilisable comme clé d'autorisation.
    pub id: String,
    pub name: String,
    pub executable: Option<String>,
    /// Mémoire physique privée : ce que la fermeture rend réellement au système.
    pub memory_bytes: u64,
    /// Part du processeur total (tous cœurs) pendant la mesure.
    pub cpu_percent: f32,
    pub window: WindowState,
    pub processes: Vec<ProcessRef>,
    /// `Some` : intouchable, quelle que soit la demande.
    pub protection: Option<ProtectionReason>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub usage: MemoryUsage,
    pub apps: Vec<RunningApp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SleepMode {
    /// Veille douce : la RAM inactive est rendue, l'application passe en mode économie et reste utilisable.
    Light,
    /// Gel complet : l'application est suspendue jusqu'à son réveil.
    Freeze,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppSleepState {
    Awake,
    Asleep,
    Frozen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CloseStatus {
    Closed,
    /// L'application a reçu la demande mais tourne encore : boîte « Enregistrer ? » ouverte, ou réduction
    /// dans la zone de notification.
    StillRunning,
    /// Aucune fenêtre à qui adresser la demande : seule la fermeture forcée est possible.
    NoWindow,
}

/// Autorisation du mode intelligent pour une application. Ne concerne que la mise en veille douce : aucune
/// autorisation ne permet de fermer ou de geler une application sans accord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AutoPermission {
    Always,
    #[default]
    Ask,
    Never,
}

impl AutoPermission {
    pub fn from_slug(slug: &str) -> Option<Self> {
        match slug {
            "always" => Some(Self::Always),
            "ask" => Some(Self::Ask),
            "never" => Some(Self::Never),
            _ => None,
        }
    }
}

pub const MIN_THRESHOLD_PERCENT: u8 = 50;
pub const MAX_THRESHOLD_PERCENT: u8 = 95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySettings {
    /// Surveillance pendant que l'application de bureau est ouverte. Désactivée par défaut.
    pub watch_enabled: bool,
    pub threshold_percent: u8,
}

impl Default for MemorySettings {
    fn default() -> Self {
        Self {
            watch_enabled: false,
            threshold_percent: 85,
        }
    }
}

impl MemorySettings {
    pub fn is_valid(&self) -> bool {
        (MIN_THRESHOLD_PERCENT..=MAX_THRESHOLD_PERCENT).contains(&self.threshold_percent)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepingApp {
    pub mode: SleepMode,
    pub processes: Vec<ProcessRef>,
}

/// État persisté, partagé par la CLI et l'application : une application gelée depuis l'interface doit
/// pouvoir être réveillée depuis la CLI, y compris après un redémarrage de Workspace Guardian.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryPolicy {
    pub settings: MemorySettings,
    pub permissions: BTreeMap<String, AutoPermission>,
    pub sleeping: BTreeMap<String, SleepingApp>,
}

impl MemoryPolicy {
    pub fn permission(&self, app_id: &str) -> AutoPermission {
        self.permissions.get(app_id).copied().unwrap_or_default()
    }

    /// Une application est en veille si l'un des processus endormis existe toujours. Relancée, elle a de
    /// nouveaux processus : elle est éveillée.
    pub fn sleep_state(&self, app: &RunningApp) -> AppSleepState {
        match self.sleeping.get(&app.id) {
            Some(record)
                if record
                    .processes
                    .iter()
                    .any(|process| app.processes.contains(process)) =>
            {
                match record.mode {
                    SleepMode::Light => AppSleepState::Asleep,
                    SleepMode::Freeze => AppSleepState::Frozen,
                }
            }
            _ => AppSleepState::Awake,
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub const MIB: u64 = 1024 * 1024;
    pub const GIB: u64 = 1024 * MIB;

    pub fn app(id: &str, memory_bytes: u64, window: WindowState) -> RunningApp {
        RunningApp {
            id: id.to_string(),
            name: id.to_string(),
            executable: None,
            memory_bytes,
            cpu_percent: 0.0,
            window,
            processes: vec![ProcessRef {
                pid: 10,
                started_at: 1,
            }],
            protection: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn used_percent_handles_an_unknown_total() {
        let unknown = MemoryUsage {
            total_bytes: 0,
            available_bytes: 0,
        };
        assert_eq!(unknown.used_percent(), 0);
        let usage = MemoryUsage {
            total_bytes: 8 * GIB,
            available_bytes: GIB,
        };
        assert_eq!(usage.used_percent(), 87);
    }

    #[test]
    fn a_restarted_app_is_awake_even_if_its_pid_was_reused() {
        let mut policy = MemoryPolicy::default();
        policy.sleeping.insert(
            "chat.exe".to_string(),
            SleepingApp {
                mode: SleepMode::Freeze,
                processes: vec![ProcessRef {
                    pid: 10,
                    started_at: 1,
                }],
            },
        );
        let mut chat = app("chat.exe", MIB, WindowState::None);
        assert_eq!(policy.sleep_state(&chat), AppSleepState::Frozen);
        chat.processes[0].started_at = 2;
        assert_eq!(policy.sleep_state(&chat), AppSleepState::Awake);
    }

    #[test]
    fn unknown_apps_default_to_ask() {
        assert_eq!(
            MemoryPolicy::default().permission("new.exe"),
            AutoPermission::Ask
        );
    }
}
