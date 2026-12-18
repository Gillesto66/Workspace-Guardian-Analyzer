//! Plan intelligent : quelles applications endormir, et lesquelles proposer à la fermeture, pour ramener la
//! mémoire utilisée sous l'objectif. Règles pondérées explicables (docs/adr/0020) — aucune donnée
//! d'apprentissage n'existe, et l'utilisateur doit pouvoir comprendre pourquoi une application est proposée.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use super::{
    AppSleepState, AutoPermission, MemoryPolicy, MemorySnapshot, MemoryUsage, RunningApp,
    WindowState,
};

/// L'objectif est placé sous le seuil de déclenchement : libérer tout juste assez relancerait le plan à la
/// première allocation.
const TARGET_MARGIN_PERCENT: u8 = 10;
/// Sous cette taille, le gain ne compense pas le coût de relecture au retour sur l'application.
const MIN_APP_BYTES: u64 = 100 * 1024 * 1024;
/// Au-delà, l'application travaille (compilation, encodage, appel) : jamais proposée. Part du processeur
/// **total** : 1 % d'une machine à 12 cœurs représente déjà 12 % d'un cœur.
const BUSY_CPU_PERCENT: f32 = 1.0;
/// Part de la mémoire privée rendue par une veille douce. Prudente : l'application en recharge une partie
/// dès qu'elle est utilisée.
const SLEEP_YIELD_PERCENT: u64 = 60;

const MEMORY_WEIGHT: f32 = 60.0;
const IDLE_WEIGHT: f32 = 25.0;
const WINDOW_WEIGHT: f32 = 15.0;
/// Part de la RAM totale à partir de laquelle le critère mémoire est maximal.
const HEAVY_SHARE: f32 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlanAction {
    Sleep,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlanReason {
    HeavyMemory,
    Idle,
    NoWindow,
    Minimized,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanItem {
    pub app_id: String,
    pub name: String,
    pub action: PlanAction,
    /// 0 à 100 : plus il est élevé, plus l'application est coûteuse et inactive.
    pub score: u8,
    pub reasons: Vec<PlanReason>,
    pub estimated_bytes: u64,
    /// Autorisé d'avance par l'utilisateur. Toujours faux pour une fermeture.
    pub automatic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RamPlan {
    pub usage: MemoryUsage,
    pub threshold_percent: u8,
    pub target_percent: u8,
    /// Mémoire à libérer pour atteindre l'objectif ; 0 si l'objectif est déjà tenu.
    pub needed_bytes: u64,
    pub estimated_bytes: u64,
    pub items: Vec<PlanItem>,
}

struct Scored<'a> {
    app: &'a RunningApp,
    score: u8,
    permission: AutoPermission,
}

/// Les veilles sont retenues par score décroissant jusqu'à couvrir le besoin. Si elles ne suffisent pas,
/// les plus grosses applications fenêtrées passent de « veille » à « fermeture », toujours
/// soumise à accord. `include_all` (demande explicite) propose toutes les veilles utiles, même quand
/// l'objectif est déjà tenu.
pub fn build_plan(snapshot: &MemorySnapshot, policy: &MemoryPolicy, include_all: bool) -> RamPlan {
    let usage = snapshot.usage;
    let threshold_percent = policy.settings.threshold_percent;
    let target_percent = threshold_percent.saturating_sub(TARGET_MARGIN_PERCENT);
    let target_bytes = percent_of(usage.total_bytes, u64::from(target_percent));
    let needed_bytes = usage.used_bytes().saturating_sub(target_bytes);

    let mut candidates: Vec<Scored<'_>> = snapshot
        .apps
        .iter()
        .filter(|app| is_candidate(app, policy))
        .map(|app| Scored {
            app,
            score: score(app, usage.total_bytes),
            permission: policy.permission(&app.id),
        })
        .collect();
    candidates.sort_by_key(|candidate| {
        (
            Reverse(candidate.score),
            Reverse(candidate.app.memory_bytes),
        )
    });

    let mut items = Vec::new();
    let mut estimated_bytes = 0_u64;
    for candidate in &candidates {
        if !include_all && estimated_bytes >= needed_bytes {
            break;
        }
        let item = sleep_item(candidate, usage.total_bytes);
        estimated_bytes += item.estimated_bytes;
        items.push(item);
    }

    if estimated_bytes < needed_bytes {
        estimated_bytes = escalate_to_close(&mut items, &candidates, estimated_bytes, needed_bytes);
    }

    RamPlan {
        usage,
        threshold_percent,
        target_percent,
        needed_bytes,
        estimated_bytes,
        items,
    }
}

fn is_candidate(app: &RunningApp, policy: &MemoryPolicy) -> bool {
    app.protection.is_none()
        && app.window != WindowState::Foreground
        && app.memory_bytes >= MIN_APP_BYTES
        && app.cpu_percent < BUSY_CPU_PERCENT
        && policy.permission(&app.id) != AutoPermission::Never
        && policy.sleep_state(app) == AppSleepState::Awake
}

fn score(app: &RunningApp, total_bytes: u64) -> u8 {
    let share = if total_bytes == 0 {
        0.0
    } else {
        app.memory_bytes as f32 / total_bytes as f32
    };
    let memory = (share / HEAVY_SHARE).min(1.0);
    let idle = 1.0 - (app.cpu_percent.max(0.0) / BUSY_CPU_PERCENT).min(1.0);
    let window = match app.window {
        WindowState::None => 1.0,
        WindowState::Minimized => 0.7,
        WindowState::Visible | WindowState::Foreground => 0.0,
    };
    (memory * MEMORY_WEIGHT + idle * IDLE_WEIGHT + window * WINDOW_WEIGHT).round() as u8
}

fn sleep_item(candidate: &Scored<'_>, total_bytes: u64) -> PlanItem {
    let app = candidate.app;
    PlanItem {
        app_id: app.id.clone(),
        name: app.name.clone(),
        action: PlanAction::Sleep,
        score: candidate.score,
        reasons: reasons(app, total_bytes),
        estimated_bytes: percent_of(app.memory_bytes, SLEEP_YIELD_PERCENT),
        automatic: candidate.permission == AutoPermission::Always,
    }
}

fn reasons(app: &RunningApp, total_bytes: u64) -> Vec<PlanReason> {
    let mut reasons = Vec::new();
    if app.memory_bytes >= percent_of(total_bytes, 5) {
        reasons.push(PlanReason::HeavyMemory);
    }
    if app.cpu_percent < BUSY_CPU_PERCENT / 4.0 {
        reasons.push(PlanReason::Idle);
    }
    match app.window {
        WindowState::None => reasons.push(PlanReason::NoWindow),
        WindowState::Minimized => reasons.push(PlanReason::Minimized),
        WindowState::Visible | WindowState::Foreground => {}
    }
    reasons
}

/// Seule une application qui a une fenêtre est proposée : elle peut demander d'enregistrer. Un processus sans
/// fenêtre (serveur, encodeur, outil lancé par un autre programme) ne se fermerait que de force. Une
/// application autorisée en veille automatique garde sa veille, sans quoi le plan demanderait un accord déjà donné.
fn escalate_to_close(
    items: &mut [PlanItem],
    candidates: &[Scored<'_>],
    mut estimated_bytes: u64,
    needed_bytes: u64,
) -> u64 {
    let mut by_size: Vec<(usize, u64)> = candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| {
            candidate.app.window != WindowState::None
                && candidate.permission != AutoPermission::Always
        })
        .map(|(index, candidate)| (index, candidate.app.memory_bytes))
        .collect();
    by_size.sort_by_key(|&(_, memory_bytes)| Reverse(memory_bytes));

    for (index, memory_bytes) in by_size {
        if estimated_bytes >= needed_bytes {
            break;
        }
        // Toutes les veilles ont été retenues quand elles ne suffisent pas : `items` et `candidates`
        // partagent alors le même ordre.
        if let Some(item) = items.get_mut(index) {
            estimated_bytes += memory_bytes - item.estimated_bytes;
            item.action = PlanAction::Close;
            item.estimated_bytes = memory_bytes;
        }
    }
    estimated_bytes
}

fn percent_of(bytes: u64, percent: u64) -> u64 {
    u64::try_from(u128::from(bytes) * u128::from(percent) / 100).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::super::{ProtectionReason, SleepMode, SleepingApp};
    use super::*;

    fn snapshot(used_gib: u64, apps: Vec<RunningApp>) -> MemorySnapshot {
        MemorySnapshot {
            usage: MemoryUsage {
                total_bytes: 16 * GIB,
                available_bytes: (16 - used_gib) * GIB,
            },
            apps,
        }
    }

    fn ids(plan: &RamPlan) -> Vec<&str> {
        plan.items.iter().map(|item| item.app_id.as_str()).collect()
    }

    #[test]
    fn nothing_is_proposed_while_the_target_is_met() {
        let state = snapshot(8, vec![app("chat.exe", GIB, WindowState::None)]);
        let plan = build_plan(&state, &MemoryPolicy::default(), false);
        assert_eq!(plan.needed_bytes, 0);
        assert!(plan.items.is_empty());
        assert_eq!(
            build_plan(&state, &MemoryPolicy::default(), true)
                .items
                .len(),
            1
        );
    }

    #[test]
    fn protected_foreground_busy_small_forbidden_and_sleeping_apps_are_never_proposed() {
        let mut protected = app("explorer.exe", GIB, WindowState::None);
        protected.protection = Some(ProtectionReason::System);
        let mut busy = app("encoder.exe", GIB, WindowState::None);
        busy.cpu_percent = 40.0;
        let sleeping = app("asleep.exe", GIB, WindowState::None);
        let mut policy = MemoryPolicy::default();
        policy
            .permissions
            .insert("never.exe".to_string(), AutoPermission::Never);
        policy.sleeping.insert(
            "asleep.exe".to_string(),
            SleepingApp {
                mode: SleepMode::Light,
                processes: sleeping.processes.clone(),
            },
        );
        let state = snapshot(
            15,
            vec![
                protected,
                busy,
                sleeping,
                app("editor.exe", GIB, WindowState::Foreground),
                app("small.exe", 10 * MIB, WindowState::None),
                app("never.exe", GIB, WindowState::None),
            ],
        );
        assert!(build_plan(&state, &policy, true).items.is_empty());
    }

    #[test]
    fn background_apps_come_before_visible_ones_of_the_same_size() {
        let state = snapshot(
            15,
            vec![
                app("visible.exe", GIB, WindowState::Visible),
                app("background.exe", GIB, WindowState::None),
            ],
        );
        let plan = build_plan(&state, &MemoryPolicy::default(), true);
        assert_eq!(ids(&plan), vec!["background.exe", "visible.exe"]);
    }

    #[test]
    fn sleeping_stops_once_the_need_is_covered() {
        // 13 Go utilisés, objectif 75 % = 12 Go : 1 Go à libérer, une veille de 2 Go en rend 1,2.
        let state = snapshot(
            13,
            vec![
                app("big.exe", 2 * GIB, WindowState::None),
                app("other.exe", GIB, WindowState::None),
            ],
        );
        let plan = build_plan(&state, &MemoryPolicy::default(), false);
        assert_eq!(ids(&plan), vec!["big.exe"]);
        assert_eq!(plan.items[0].action, PlanAction::Sleep);
        assert!(plan.estimated_bytes >= plan.needed_bytes);
    }

    #[test]
    fn closing_is_proposed_only_when_sleeping_is_not_enough_and_is_never_automatic() {
        let mut policy = MemoryPolicy::default();
        policy
            .permissions
            .insert("allowed.exe".to_string(), AutoPermission::Always);
        let state = snapshot(
            16,
            vec![
                app("allowed.exe", 2 * GIB, WindowState::None),
                app("server.exe", GIB, WindowState::None),
                app("editor.exe", GIB, WindowState::Minimized),
            ],
        );
        let plan = build_plan(&state, &policy, false);
        let action = |id: &str| {
            plan.items
                .iter()
                .find(|item| item.app_id == id)
                .map(|item| (item.action, item.automatic))
        };
        assert_eq!(action("allowed.exe"), Some((PlanAction::Sleep, true)));
        assert_eq!(action("editor.exe"), Some((PlanAction::Close, false)));
        assert_eq!(action("server.exe"), Some((PlanAction::Sleep, false)));
        let sum: u64 = plan.items.iter().map(|item| item.estimated_bytes).sum();
        assert_eq!(sum, plan.estimated_bytes);
    }

    #[test]
    fn extreme_values_keep_the_score_between_0_and_100() {
        let mut odd = app("odd.exe", u64::MAX, WindowState::None);
        odd.cpu_percent = -1.0;
        assert_eq!(score(&odd, 16 * GIB), 100);
        assert!(score(&odd, 0) <= 100);
        odd.cpu_percent = f32::NAN;
        assert!(score(&odd, 16 * GIB) <= 100);
    }
}
