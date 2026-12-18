//! « Libérer de la RAM » (docs/adr/0020) : veille, gel et fermeture à la demande, et mode intelligent
//! semi-automatique. Deux règles ne dépendent d'aucun réglage : une application protégée n'est jamais
//! touchée, et seule la veille douce peut être automatique.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use wg_domain::errors::DomainError;
use wg_domain::ports::{MemoryPolicyPort, MemoryPort, ToolkitJournalPort};
use wg_domain::toolkit::journal::{ToolkitJournalEntry, ToolkitOperationKind};
use wg_domain::toolkit::memory::{
    build_plan, AppSleepState, AutoPermission, CloseStatus, MemoryPolicy, MemorySettings,
    MemorySnapshot, MemoryUsage, PlanAction, RamPlan, RunningApp, SleepMode, SleepingApp,
    WindowState,
};

use super::record;
use crate::errors::ApplicationResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppMemoryView {
    #[serde(flatten)]
    pub app: RunningApp,
    pub state: AppSleepState,
    pub permission: AutoPermission,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryOverview {
    pub usage: MemoryUsage,
    pub settings: MemorySettings,
    pub apps: Vec<AppMemoryView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RamActionKind {
    Sleep,
    Freeze,
    Close,
    /// Fermeture forcée : le travail non enregistré est perdu.
    ForceClose,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RamAction {
    pub app_id: String,
    pub kind: RamActionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RamActionOutcome {
    pub app_id: String,
    pub name: String,
    pub kind: RamActionKind,
    pub success: bool,
    /// Renseigné pour une fermeture : `still-running` et `no-window` appellent une décision de l'utilisateur.
    pub close_status: Option<CloseStatus>,
    /// Baisse mesurée de la mémoire de l'application.
    pub freed_bytes: u64,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RamReport {
    pub before: MemoryUsage,
    pub after: MemoryUsage,
    pub outcomes: Vec<RamActionOutcome>,
}

/// Résultat d'un passage automatique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoPassReport {
    pub usage: MemoryUsage,
    /// Le seuil était dépassé.
    pub triggered: bool,
    /// Veilles exécutées sous autorisation permanente.
    pub executed: Vec<RamActionOutcome>,
    /// Ce qui reste à décider par l'utilisateur.
    pub pending: Option<RamPlan>,
}

pub struct ManageMemoryUseCase {
    memory: Arc<dyn MemoryPort>,
    policy: Arc<dyn MemoryPolicyPort>,
    journal: Arc<dyn ToolkitJournalPort>,
    /// Sérialise les cycles lecture-modification-écriture de la politique et les actions : deux gels
    /// simultanés de la même application la suspendraient deux fois.
    exclusive: Mutex<()>,
}

impl ManageMemoryUseCase {
    pub fn new(
        memory: Arc<dyn MemoryPort>,
        policy: Arc<dyn MemoryPolicyPort>,
        journal: Arc<dyn ToolkitJournalPort>,
    ) -> Self {
        Self {
            memory,
            policy,
            journal,
            exclusive: Mutex::new(()),
        }
    }

    /// Applications en cours, les plus gourmandes d'abord.
    pub async fn overview(&self) -> ApplicationResult<MemoryOverview> {
        let snapshot = self.memory.snapshot().await?;
        let policy = self.policy.load()?;
        let mut apps: Vec<AppMemoryView> = snapshot
            .apps
            .into_iter()
            .map(|app| AppMemoryView {
                state: policy.sleep_state(&app),
                permission: policy.permission(&app.id),
                app,
            })
            .collect();
        apps.sort_by_key(|view| std::cmp::Reverse(view.app.memory_bytes));
        Ok(MemoryOverview {
            usage: snapshot.usage,
            settings: policy.settings,
            apps,
        })
    }

    /// Plan à la demande : toutes les veilles utiles, même sous le seuil.
    pub async fn plan(&self) -> ApplicationResult<RamPlan> {
        let snapshot = self.memory.snapshot().await?;
        Ok(build_plan(&snapshot, &self.policy.load()?, true))
    }

    /// Exécute des actions validées par l'utilisateur. Un échec n'interrompt pas les suivantes.
    pub async fn apply(&self, actions: &[RamAction]) -> ApplicationResult<RamReport> {
        let _guard = self.exclusive.lock().await;
        self.apply_locked(actions).await
    }

    async fn apply_locked(&self, actions: &[RamAction]) -> ApplicationResult<RamReport> {
        let snapshot = self.memory.snapshot().await?;
        let mut outcomes = Vec::with_capacity(actions.len());
        for action in actions {
            let app = snapshot.apps.iter().find(|app| app.id == action.app_id);
            let outcome = match app {
                Some(app) => self.apply_one(app, action.kind).await,
                None => Err(DomainError::UnknownItem {
                    id: action.app_id.clone(),
                }),
            };
            let name = app.map_or_else(|| action.app_id.clone(), |app| app.name.clone());
            outcomes.push(match outcome {
                Ok(close_status) => RamActionOutcome {
                    app_id: action.app_id.clone(),
                    name,
                    kind: action.kind,
                    success: close_status.is_none_or(|status| status == CloseStatus::Closed),
                    close_status,
                    freed_bytes: 0,
                    message: None,
                },
                Err(error) => RamActionOutcome {
                    app_id: action.app_id.clone(),
                    name,
                    kind: action.kind,
                    success: false,
                    close_status: None,
                    freed_bytes: 0,
                    message: Some(error.to_string()),
                },
            });
        }

        let after = self.memory.snapshot().await?;
        for outcome in &mut outcomes {
            if outcome.success {
                outcome.freed_bytes = memory_of(&snapshot, &outcome.app_id)
                    .saturating_sub(memory_of(&after, &outcome.app_id));
            }
            self.journalize(outcome);
        }
        Ok(RamReport {
            before: snapshot.usage,
            after: after.usage,
            outcomes,
        })
    }

    async fn apply_one(
        &self,
        app: &RunningApp,
        kind: RamActionKind,
    ) -> Result<Option<CloseStatus>, DomainError> {
        if app.protection.is_some() {
            return Err(DomainError::ProtectedItem {
                name: app.name.clone(),
            });
        }
        let state = self.policy.load()?.sleep_state(app);
        match kind {
            RamActionKind::Sleep | RamActionKind::Freeze => {
                let mode = if kind == RamActionKind::Freeze {
                    SleepMode::Freeze
                } else {
                    SleepMode::Light
                };
                if state == AppSleepState::Frozen {
                    return Ok(None);
                }
                // Consigné avant d'agir : si Workspace Guardian s'arrête pendant un gel, l'application
                // reste connue comme gelée et peut être réveillée.
                self.update_policy(|policy| {
                    policy.sleeping.insert(
                        app.id.clone(),
                        SleepingApp {
                            mode,
                            processes: app.processes.clone(),
                        },
                    );
                })?;
                if let Err(error) = self.memory.sleep(app, mode).await {
                    // Un gel partiel est défait : l'application ne reste jamais à moitié suspendue.
                    if self.memory.wake(app, mode).await.is_ok() {
                        self.forget_sleep(&app.id)?;
                    }
                    return Err(error);
                }
                Ok(None)
            }
            RamActionKind::Close | RamActionKind::ForceClose => {
                let force = kind == RamActionKind::ForceClose;
                // Une application gelée ne peut pas traiter la demande de fermeture.
                if state == AppSleepState::Frozen && !force {
                    self.memory.wake(app, SleepMode::Freeze).await?;
                    self.forget_sleep(&app.id)?;
                }
                let status = self.memory.close(app, force).await?;
                if status == CloseStatus::Closed {
                    self.forget_sleep(&app.id)?;
                }
                Ok(Some(status))
            }
        }
    }

    pub async fn wake(&self, app_id: &str) -> ApplicationResult<()> {
        let _guard = self.exclusive.lock().await;
        let snapshot = self.memory.snapshot().await?;
        self.wake_locked(&snapshot, app_id).await
    }

    /// Réveille toutes les applications en veille ou gelées ; renvoie leurs noms.
    pub async fn wake_all(&self) -> ApplicationResult<Vec<String>> {
        let _guard = self.exclusive.lock().await;
        let snapshot = self.memory.snapshot().await?;
        let policy = self.policy.load()?;
        let mut names = Vec::new();
        let mut first_error = None;
        for app in &snapshot.apps {
            if policy.sleep_state(app) == AppSleepState::Awake {
                continue;
            }
            match self.wake_locked(&snapshot, &app.id).await {
                Ok(()) => names.push(app.name.clone()),
                Err(error) => first_error = first_error.or(Some(error)),
            }
        }
        first_error.map_or(Ok(names), Err)
    }

    async fn wake_locked(&self, snapshot: &MemorySnapshot, app_id: &str) -> ApplicationResult<()> {
        let Some(app) = snapshot.apps.iter().find(|app| app.id == app_id) else {
            // L'application a été fermée entre-temps : il ne reste que sa trace à effacer.
            self.forget_sleep(app_id)?;
            return Err(DomainError::UnknownItem {
                id: app_id.to_string(),
            }
            .into());
        };
        let policy = self.policy.load()?;
        let mode = match policy.sleep_state(app) {
            AppSleepState::Awake => return Ok(()),
            AppSleepState::Asleep => SleepMode::Light,
            AppSleepState::Frozen => SleepMode::Freeze,
        };
        // Seuls les processus effectivement endormis sont réveillés : ceux lancés depuis n'ont rien à
        // défaire.
        let mut recorded = app.clone();
        if let Some(record) = policy.sleeping.get(app_id) {
            recorded
                .processes
                .retain(|process| record.processes.contains(process));
        }
        let result = self.memory.wake(&recorded, mode).await;
        record(
            &self.journal,
            ToolkitJournalEntry::new(
                ToolkitOperationKind::MemoryWake,
                app_id,
                result
                    .as_ref()
                    .map_or_else(ToString::to_string, |()| app.name.clone()),
                result.is_ok(),
            ),
        );
        result?;
        self.forget_sleep(app_id)?;
        Ok(())
    }

    pub async fn set_permission(
        &self,
        app_id: &str,
        permission: AutoPermission,
    ) -> ApplicationResult<()> {
        let _guard = self.exclusive.lock().await;
        self.update_policy(|policy| {
            if permission == AutoPermission::default() {
                policy.permissions.remove(app_id);
            } else {
                policy.permissions.insert(app_id.to_string(), permission);
            }
        })?;
        Ok(())
    }

    pub fn settings(&self) -> ApplicationResult<MemorySettings> {
        Ok(self.policy.load()?.settings)
    }

    pub async fn set_settings(&self, settings: MemorySettings) -> ApplicationResult<()> {
        if !settings.is_valid() {
            return Err(DomainError::Unexpected(format!(
                "seuil invalide : {} % (attendu entre 50 et 95)",
                settings.threshold_percent
            ))
            .into());
        }
        let _guard = self.exclusive.lock().await;
        self.update_policy(|policy| policy.settings = settings)?;
        Ok(())
    }

    /// Un passage du mode intelligent. Sous le seuil, ne fait que rendre ses performances à une application
    /// en veille douce revenue au premier plan. Au-dessus, endort les applications autorisées en permanence
    /// et renvoie le reste du plan, à valider.
    pub async fn auto_pass(&self) -> ApplicationResult<AutoPassReport> {
        let _guard = self.exclusive.lock().await;
        let snapshot = self.memory.snapshot().await?;
        let policy = self.policy.load()?;
        for app in &snapshot.apps {
            if app.window == WindowState::Foreground
                && policy.sleep_state(app) == AppSleepState::Asleep
            {
                self.wake_locked(&snapshot, &app.id).await?;
            }
        }

        let usage = snapshot.usage;
        if usage.used_percent() < policy.settings.threshold_percent {
            return Ok(AutoPassReport {
                usage,
                triggered: false,
                executed: Vec::new(),
                pending: None,
            });
        }

        let mut plan = build_plan(&snapshot, &policy, false);
        let (automatic, to_confirm): (Vec<_>, Vec<_>) = plan
            .items
            .drain(..)
            .partition(|item| item.automatic && item.action == PlanAction::Sleep);
        let actions: Vec<RamAction> = automatic
            .into_iter()
            .map(|item| RamAction {
                app_id: item.app_id,
                kind: RamActionKind::Sleep,
            })
            .collect();
        let (executed, usage) = if actions.is_empty() {
            (Vec::new(), usage)
        } else {
            let report = self.apply_locked(&actions).await?;
            (report.outcomes, report.after)
        };
        plan.usage = usage;
        plan.estimated_bytes = to_confirm.iter().map(|item| item.estimated_bytes).sum();
        plan.items = to_confirm;
        Ok(AutoPassReport {
            usage,
            triggered: true,
            executed,
            pending: (!plan.items.is_empty()).then_some(plan),
        })
    }

    fn update_policy(&self, change: impl FnOnce(&mut MemoryPolicy)) -> Result<(), DomainError> {
        let mut policy = self.policy.load()?;
        change(&mut policy);
        self.policy.save(&policy)
    }

    fn forget_sleep(&self, app_id: &str) -> Result<(), DomainError> {
        self.update_policy(|policy| {
            policy.sleeping.remove(app_id);
        })
    }

    fn journalize(&self, outcome: &RamActionOutcome) {
        let kind = match outcome.kind {
            RamActionKind::Sleep => ToolkitOperationKind::MemorySleep,
            RamActionKind::Freeze => ToolkitOperationKind::MemoryFreeze,
            RamActionKind::Close | RamActionKind::ForceClose => ToolkitOperationKind::MemoryClose,
        };
        let detail = match (&outcome.message, outcome.close_status) {
            (Some(message), _) => message.clone(),
            (None, Some(CloseStatus::StillRunning)) => "toujours ouverte".to_string(),
            (None, Some(CloseStatus::NoWindow)) => "aucune fenêtre à fermer".to_string(),
            (None, _) if outcome.kind == RamActionKind::ForceClose => {
                format!("{} (forcée)", outcome.name)
            }
            (None, _) => outcome.name.clone(),
        };
        let mut entry = ToolkitJournalEntry::new(kind, &outcome.app_id, detail, outcome.success);
        if outcome.success {
            entry = entry.with_freed_bytes(outcome.freed_bytes);
        }
        record(&self.journal, entry);
    }
}

fn memory_of(snapshot: &MemorySnapshot, app_id: &str) -> u64 {
    snapshot
        .apps
        .iter()
        .find(|app| app.id == app_id)
        .map_or(0, |app| app.memory_bytes)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use async_trait::async_trait;
    use wg_domain::toolkit::memory::{ProcessRef, ProtectionReason};

    use super::super::test_support::MemoryJournal;
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    /// Poste simulé : endormir divise la mémoire par deux, fermer retire l'application.
    struct FakePc {
        apps: StdMutex<Vec<RunningApp>>,
        available: u64,
        calls: StdMutex<Vec<String>>,
        freeze_fails: bool,
        stubborn: bool,
    }

    impl FakePc {
        fn new(apps: Vec<RunningApp>, available: u64) -> Self {
            Self {
                apps: StdMutex::new(apps),
                available,
                calls: StdMutex::default(),
                freeze_fails: false,
                stubborn: false,
            }
        }

        fn call(&self, text: String) {
            self.calls.lock().unwrap().push(text);
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl MemoryPort for FakePc {
        async fn snapshot(&self) -> Result<MemorySnapshot, DomainError> {
            Ok(MemorySnapshot {
                usage: MemoryUsage {
                    total_bytes: 16 * GIB,
                    available_bytes: self.available,
                },
                apps: self.apps.lock().unwrap().clone(),
            })
        }

        async fn sleep(&self, app: &RunningApp, mode: SleepMode) -> Result<(), DomainError> {
            self.call(format!("sleep {} {mode:?}", app.id));
            if self.freeze_fails && mode == SleepMode::Freeze {
                return Err(DomainError::Unexpected("refusé".to_string()));
            }
            for running in self.apps.lock().unwrap().iter_mut() {
                if running.id == app.id {
                    running.memory_bytes /= 2;
                }
            }
            Ok(())
        }

        async fn wake(&self, app: &RunningApp, mode: SleepMode) -> Result<(), DomainError> {
            self.call(format!("wake {} {mode:?}", app.id));
            Ok(())
        }

        async fn close(&self, app: &RunningApp, force: bool) -> Result<CloseStatus, DomainError> {
            self.call(format!("close {} {force}", app.id));
            if self.stubborn && !force {
                return Ok(CloseStatus::StillRunning);
            }
            self.apps
                .lock()
                .unwrap()
                .retain(|running| running.id != app.id);
            Ok(CloseStatus::Closed)
        }
    }

    #[derive(Default)]
    struct MemoryPolicyStore(StdMutex<MemoryPolicy>);

    impl MemoryPolicyPort for MemoryPolicyStore {
        fn load(&self) -> Result<MemoryPolicy, DomainError> {
            Ok(self.0.lock().unwrap().clone())
        }

        fn save(&self, policy: &MemoryPolicy) -> Result<(), DomainError> {
            *self.0.lock().unwrap() = policy.clone();
            Ok(())
        }
    }

    fn app(id: &str, window: WindowState) -> RunningApp {
        RunningApp {
            id: id.to_string(),
            name: id.to_string(),
            executable: None,
            memory_bytes: 2 * GIB,
            cpu_percent: 0.0,
            window,
            processes: vec![ProcessRef {
                pid: 1,
                started_at: 1,
            }],
            protection: None,
        }
    }

    struct Bench {
        pc: Arc<FakePc>,
        journal: Arc<MemoryJournal>,
        use_case: ManageMemoryUseCase,
    }

    fn bench(pc: FakePc) -> Bench {
        let pc = Arc::new(pc);
        let journal = Arc::new(MemoryJournal::default());
        let use_case = ManageMemoryUseCase::new(
            pc.clone(),
            Arc::new(MemoryPolicyStore::default()),
            journal.clone(),
        );
        Bench {
            pc,
            journal,
            use_case,
        }
    }

    fn action(id: &str, kind: RamActionKind) -> [RamAction; 1] {
        [RamAction {
            app_id: id.to_string(),
            kind,
        }]
    }

    #[tokio::test]
    async fn a_protected_app_is_never_touched_even_on_explicit_request() {
        let mut system = app("explorer.exe", WindowState::None);
        system.protection = Some(ProtectionReason::System);
        let bench = bench(FakePc::new(vec![system], GIB));
        for kind in [
            RamActionKind::Sleep,
            RamActionKind::Freeze,
            RamActionKind::Close,
            RamActionKind::ForceClose,
        ] {
            let report = bench
                .use_case
                .apply(&action("explorer.exe", kind))
                .await
                .unwrap();
            assert!(!report.outcomes[0].success);
        }
        assert!(bench.pc.calls().is_empty());
        assert_eq!(bench.journal.snapshot().len(), 4);
    }

    #[tokio::test]
    async fn a_frozen_app_is_tracked_never_frozen_twice_and_can_be_woken() {
        let bench = bench(FakePc::new(vec![app("chat.exe", WindowState::None)], GIB));
        let freeze = action("chat.exe", RamActionKind::Freeze);
        let report = bench.use_case.apply(&freeze).await.unwrap();
        assert_eq!(report.outcomes[0].freed_bytes, GIB);
        bench.use_case.apply(&freeze).await.unwrap();
        let overview = bench.use_case.overview().await.unwrap();
        assert_eq!(overview.apps[0].state, AppSleepState::Frozen);

        assert_eq!(bench.use_case.wake_all().await.unwrap(), vec!["chat.exe"]);
        let overview = bench.use_case.overview().await.unwrap();
        assert_eq!(overview.apps[0].state, AppSleepState::Awake);
        assert_eq!(
            bench.pc.calls(),
            vec!["sleep chat.exe Freeze", "wake chat.exe Freeze"]
        );
    }

    #[tokio::test]
    async fn a_failed_freeze_is_rolled_back() {
        let mut pc = FakePc::new(vec![app("chat.exe", WindowState::None)], GIB);
        pc.freeze_fails = true;
        let bench = bench(pc);
        let report = bench
            .use_case
            .apply(&action("chat.exe", RamActionKind::Freeze))
            .await
            .unwrap();
        assert!(!report.outcomes[0].success);
        let overview = bench.use_case.overview().await.unwrap();
        assert_eq!(overview.apps[0].state, AppSleepState::Awake);
    }

    #[tokio::test]
    async fn an_app_that_refuses_to_close_is_reported_and_never_force_closed() {
        let mut pc = FakePc::new(vec![app("editor.exe", WindowState::Visible)], GIB);
        pc.stubborn = true;
        let bench = bench(pc);
        let report = bench
            .use_case
            .apply(&action("editor.exe", RamActionKind::Close))
            .await
            .unwrap();
        assert!(!report.outcomes[0].success);
        assert_eq!(
            report.outcomes[0].close_status,
            Some(CloseStatus::StillRunning)
        );
        assert_eq!(bench.pc.calls(), vec!["close editor.exe false"]);
    }

    #[tokio::test]
    async fn the_auto_pass_only_sleeps_allowed_apps_and_returns_the_rest_to_confirm() {
        let bench = bench(FakePc::new(
            vec![
                app("allowed.exe", WindowState::None),
                app("other.exe", WindowState::None),
            ],
            0,
        ));
        bench
            .use_case
            .set_permission("allowed.exe", AutoPermission::Always)
            .await
            .unwrap();
        let report = bench.use_case.auto_pass().await.unwrap();
        assert!(report.triggered);
        assert_eq!(bench.pc.calls(), vec!["sleep allowed.exe Light"]);
        let pending = report.pending.expect("a plan must remain to confirm");
        assert_eq!(pending.items.len(), 1);
        assert_eq!(pending.items[0].app_id, "other.exe");
    }

    #[tokio::test]
    async fn below_the_threshold_the_auto_pass_does_nothing() {
        let bench = bench(FakePc::new(
            vec![app("allowed.exe", WindowState::None)],
            10 * GIB,
        ));
        bench
            .use_case
            .set_permission("allowed.exe", AutoPermission::Always)
            .await
            .unwrap();
        let report = bench.use_case.auto_pass().await.unwrap();
        assert!(!report.triggered && report.pending.is_none());
        assert!(bench.pc.calls().is_empty());
    }

    #[tokio::test]
    async fn an_out_of_range_threshold_is_refused() {
        let bench = bench(FakePc::new(Vec::new(), GIB));
        let result = bench
            .use_case
            .set_settings(MemorySettings {
                watch_enabled: true,
                threshold_percent: 10,
            })
            .await;
        assert!(result.is_err());
        assert_eq!(
            bench.use_case.settings().unwrap(),
            MemorySettings::default()
        );
    }
}
