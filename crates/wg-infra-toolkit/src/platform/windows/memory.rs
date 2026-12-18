//! « Libérer de la RAM » sous Windows (docs/adr/0020). Chaque écriture rouvre le processus et revérifie son
//! instant de création et sa protection : entre l'affichage et l'action, un PID peut avoir changé de
//! propriétaire.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{FILETIME, HANDLE};
use windows_sys::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, ProcessMemoryPriority, ProcessPowerThrottling, SetProcessInformation,
    TerminateProcess, MEMORY_PRIORITY_INFORMATION, MEMORY_PRIORITY_LOW, MEMORY_PRIORITY_NORMAL,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_SET_QUOTA, PROCESS_SUSPEND_RESUME, PROCESS_TERMINATE,
};

use wg_domain::errors::DomainError;
use wg_domain::toolkit::memory::{
    protection_for_executable, CloseStatus, MemorySnapshot, MemoryUsage, ProcessRef,
    ProtectionReason, RunningApp, SleepMode, WindowState,
};

use super::process_list::{executable_path, open_process, session_processes, OwnedProcess};
use super::window_list::{app_windows, request_close, AppWindow};

const CPU_SAMPLE: Duration = Duration::from_millis(250);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
const CLOSE_POLL: Duration = Duration::from_millis(100);

// Non documentées mais stables depuis Windows XP ; ce sont les fonctions qu'utilise le Moniteur de
// ressources pour « Suspendre le processus ». Il n'existe pas d'équivalent documenté par processus.
#[link(name = "ntdll")]
extern "system" {
    fn NtSuspendProcess(process: HANDLE) -> i32;
    fn NtResumeProcess(process: HANDLE) -> i32;
}

pub fn usage() -> Result<MemoryUsage, DomainError> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        // SAFETY : structure de nombres, dont la représentation nulle est valide.
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY : `status` est valide en écriture et `dwLength` contient sa taille, comme exigé.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return Err(last_error("lecture de la mémoire"));
    }
    Ok(MemoryUsage {
        total_bytes: status.ullTotalPhys,
        available_bytes: status.ullAvailPhys,
    })
}

struct Measured {
    app_id: String,
    path: Option<String>,
    reference: ProcessRef,
    memory_bytes: u64,
    cpu_before: u64,
    handle: Option<OwnedProcess>,
}

pub fn snapshot() -> Result<MemorySnapshot, DomainError> {
    let processes = session_processes()?;
    let guardian = guardian_processes(&processes);
    let windows = app_windows();

    let sampling_started = Instant::now();
    let measured: Vec<Measured> = processes
        .iter()
        .map(|process| {
            let handle = open_process(process.pid, PROCESS_QUERY_LIMITED_INFORMATION).ok();
            let times = handle.as_ref().and_then(process_times);
            Measured {
                app_id: process.name.to_lowercase(),
                path: handle.as_ref().and_then(executable_path),
                reference: ProcessRef {
                    pid: process.pid,
                    started_at: times.map_or(0, |times| times.created),
                },
                memory_bytes: handle.as_ref().map_or(0, private_memory),
                cpu_before: times.map_or(0, |times| times.cpu),
                handle,
            }
        })
        .collect();
    std::thread::sleep(CPU_SAMPLE);

    let windows_directory = windows_directory();
    let mut apps: HashMap<String, RunningApp> = HashMap::new();
    for process in measured {
        let cpu_after = process
            .handle
            .as_ref()
            .and_then(process_times)
            .map_or(process.cpu_before, |times| times.cpu);
        let cpu = cpu_percent(
            cpu_after.saturating_sub(process.cpu_before),
            sampling_started.elapsed(),
        );
        let protection = if guardian.contains(&process.reference.pid) {
            Some(ProtectionReason::WorkspaceGuardian)
        } else {
            protection_for_executable(&process.app_id, process.path.as_deref(), &windows_directory)
        };
        let window = window_state(process.reference.pid, &windows);

        let app = apps
            .entry(process.app_id.clone())
            .or_insert_with(|| RunningApp {
                name: fallback_name(&process.app_id),
                id: process.app_id,
                executable: None,
                memory_bytes: 0,
                cpu_percent: 0.0,
                window: WindowState::None,
                processes: Vec::new(),
                protection: None,
            });
        app.memory_bytes += process.memory_bytes;
        app.cpu_percent += cpu;
        app.window = most_visible(app.window, window);
        app.processes.push(process.reference);
        // Un seul processus protégé protège toute l'application.
        app.protection = app.protection.or(protection);
        app.executable = app.executable.take().or(process.path);
    }

    let mut apps: Vec<RunningApp> = apps.into_values().collect();
    for app in &mut apps {
        if let Some(description) = app
            .executable
            .as_deref()
            .and_then(super::file_description::file_description)
        {
            app.name = description;
        }
    }
    Ok(MemorySnapshot {
        usage: usage()?,
        apps,
    })
}

/// Workspace Guardian et ses ancêtres (terminal, éditeur qui héberge le terminal) : geler l'un d'eux
/// gèlerait le seul programme capable de le réveiller.
fn guardian_processes(processes: &[super::process_list::ProcessEntry]) -> HashSet<u32> {
    let parents: HashMap<u32, u32> = processes
        .iter()
        .map(|process| (process.pid, process.parent_pid))
        .collect();
    let mut guardian: HashSet<u32> = processes
        .iter()
        .filter(|process| {
            let name = process.name.to_lowercase();
            name == "wg.exe" || name.starts_with("workspace-guardian")
        })
        .map(|process| process.pid)
        .collect();
    let mut current = std::process::id();
    guardian.insert(current);
    while let Some(&parent) = parents.get(&current) {
        if !guardian.insert(parent) {
            break;
        }
        current = parent;
    }
    guardian
}

fn window_state(pid: u32, windows: &[AppWindow]) -> WindowState {
    windows
        .iter()
        .filter(|window| window.pid == pid)
        .map(|window| window.state)
        .fold(WindowState::None, most_visible)
}

fn most_visible(left: WindowState, right: WindowState) -> WindowState {
    let rank = |state: WindowState| match state {
        WindowState::None => 0,
        WindowState::Minimized => 1,
        WindowState::Visible => 2,
        WindowState::Foreground => 3,
    };
    if rank(right) > rank(left) {
        right
    } else {
        left
    }
}

fn fallback_name(app_id: &str) -> String {
    app_id.strip_suffix(".exe").unwrap_or(app_id).to_string()
}

pub fn sleep(app: &RunningApp, mode: SleepMode) -> Result<(), DomainError> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION
        | PROCESS_SET_INFORMATION
        | PROCESS_SET_QUOTA
        | if mode == SleepMode::Freeze {
            PROCESS_SUSPEND_RESUME
        } else {
            0
        };
    let handles = open_for_write(app, access)?;
    if handles.is_empty() {
        return Err(gone(app));
    }
    if mode == SleepMode::Freeze {
        for handle in &handles {
            // SAFETY : handle valide, ouvert avec PROCESS_SUSPEND_RESUME.
            let status = unsafe { NtSuspendProcess(handle.raw()) };
            if status < 0 {
                return Err(DomainError::CommandFailed {
                    command: format!("suspension de « {} »", app.name),
                    message: format!("NTSTATUS {status:#x}"),
                });
            }
        }
    }
    for handle in &handles {
        set_economy(handle, true);
        // SAFETY : handle valide, ouvert avec PROCESS_SET_QUOTA. Un échec laisse la mémoire en place.
        unsafe { K32EmptyWorkingSet(handle.raw()) };
    }
    Ok(())
}

pub fn wake(app: &RunningApp, mode: SleepMode) -> Result<(), DomainError> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION
        | PROCESS_SET_INFORMATION
        | if mode == SleepMode::Freeze {
            PROCESS_SUSPEND_RESUME
        } else {
            0
        };
    for handle in &open_for_write(app, access)? {
        if mode == SleepMode::Freeze {
            // SAFETY : handle valide, ouvert avec PROCESS_SUSPEND_RESUME. Sans effet sur un processus
            // qui n'est pas suspendu.
            let status = unsafe { NtResumeProcess(handle.raw()) };
            if status < 0 {
                return Err(DomainError::CommandFailed {
                    command: format!("réveil de « {} »", app.name),
                    message: format!("NTSTATUS {status:#x}"),
                });
            }
        }
        set_economy(handle, false);
    }
    Ok(())
}

pub fn close(app: &RunningApp, force: bool) -> Result<CloseStatus, DomainError> {
    if force {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE;
        for handle in &open_for_write(app, access)? {
            // SAFETY : handle valide, ouvert avec PROCESS_TERMINATE. Un échec (processus déjà en train de
            // se terminer à la suite de son parent) est constaté par `wait_for_exit`.
            unsafe { TerminateProcess(handle.raw(), 1) };
        }
    } else {
        // Même contrôle que les autres actions, avant d'adresser la moindre demande.
        open_for_write(app, PROCESS_QUERY_LIMITED_INFORMATION)?;
        let pids: HashSet<u32> = app.processes.iter().map(|process| process.pid).collect();
        let windows: Vec<AppWindow> = app_windows()
            .into_iter()
            .filter(|window| pids.contains(&window.pid))
            .collect();
        if windows.is_empty() {
            return Ok(CloseStatus::NoWindow);
        }
        for window in &windows {
            request_close(window);
        }
    }
    Ok(wait_for_exit(app))
}

fn wait_for_exit(app: &RunningApp) -> CloseStatus {
    let started = Instant::now();
    loop {
        if !app.processes.iter().any(is_alive) {
            return CloseStatus::Closed;
        }
        if started.elapsed() >= CLOSE_TIMEOUT {
            return CloseStatus::StillRunning;
        }
        std::thread::sleep(CLOSE_POLL);
    }
}

fn is_alive(process: &ProcessRef) -> bool {
    open_process(process.pid, PROCESS_QUERY_LIMITED_INFORMATION)
        .ok()
        .and_then(|handle| process_times(&handle))
        .is_some_and(|times| times.created == process.started_at && !times.exited)
}

/// Ouvre tous les processus de l'application avant d'agir sur le premier : un refus d'accès annule
/// l'opération entière au lieu de la laisser à moitié faite. Les processus terminés depuis la mesure sont
/// ignorés.
fn open_for_write(app: &RunningApp, access: u32) -> Result<Vec<OwnedProcess>, DomainError> {
    let windows_directory = windows_directory();
    let mut handles = Vec::with_capacity(app.processes.len());
    for process in &app.processes {
        if !is_alive(process) {
            continue;
        }
        let handle = match open_process(process.pid, access) {
            Ok(handle) => handle,
            Err(_) if !is_alive(process) => continue,
            Err(error) => {
                return Err(DomainError::CommandFailed {
                    command: format!("accès à « {} »", app.name),
                    message: format!("{error} (application lancée en administrateur ?)"),
                })
            }
        };
        if process_times(&handle).is_none_or(|times| times.created != process.started_at) {
            continue;
        }
        let path = executable_path(&handle);
        if process.pid == std::process::id()
            || protection_for_executable(&app.id, path.as_deref(), &windows_directory).is_some()
        {
            return Err(DomainError::ProtectedItem {
                name: app.name.clone(),
            });
        }
        handles.push(handle);
    }
    Ok(handles)
}

/// Mode économie de Windows (EcoQoS) et priorité mémoire basse : Windows reprend d'abord la RAM de cette
/// application. La priorité processeur n'est pas abaissée, l'application reste utilisable. Meilleur
/// effort : absent des anciennes versions de Windows, sans conséquence sur la RAM rendue.
fn set_economy(handle: &OwnedProcess, enabled: bool) {
    let throttling = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // Masque nul au réveil : Windows reprend la gestion automatique.
        ControlMask: if enabled {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
        StateMask: if enabled {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    let priority = MEMORY_PRIORITY_INFORMATION {
        MemoryPriority: if enabled {
            MEMORY_PRIORITY_LOW
        } else {
            MEMORY_PRIORITY_NORMAL
        },
    };
    // SAFETY : handle valide ouvert avec PROCESS_SET_INFORMATION ; chaque pointeur désigne la structure
    // attendue par la classe d'information, avec sa taille exacte.
    unsafe {
        SetProcessInformation(
            handle.raw(),
            ProcessPowerThrottling,
            std::ptr::from_ref(&throttling).cast(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        SetProcessInformation(
            handle.raw(),
            ProcessMemoryPriority,
            std::ptr::from_ref(&priority).cast(),
            size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
        );
    }
}

/// Mémoire physique privée ; à défaut (Windows antérieur à 22H2), jeu de travail complet.
fn private_memory(handle: &OwnedProcess) -> u64 {
    // SAFETY : structures de nombres, représentation nulle valide ; la taille transmise est celle de la
    // structure pointée, que la fonction utilise pour reconnaître la version demandée.
    unsafe {
        let mut detailed: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        if K32GetProcessMemoryInfo(
            handle.raw(),
            std::ptr::from_mut(&mut detailed).cast::<PROCESS_MEMORY_COUNTERS>(),
            size,
        ) != 0
        {
            return detailed.PrivateWorkingSetSize as u64;
        }
        let mut basic: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(handle.raw(), &mut basic, size) != 0 {
            return basic.WorkingSetSize as u64;
        }
    }
    0
}

#[derive(Clone, Copy)]
struct ProcessTimes {
    created: u64,
    /// Temps processeur cumulé, en unités de 100 ns.
    cpu: u64,
    exited: bool,
}

fn process_times(handle: &OwnedProcess) -> Option<ProcessTimes> {
    const ZERO: FILETIME = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (ZERO, ZERO, ZERO, ZERO);
    // SAFETY : handle valide, quatre pointeurs valides en écriture.
    let success = unsafe {
        GetProcessTimes(
            handle.raw(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    (success != 0).then(|| ProcessTimes {
        created: ticks(created),
        cpu: ticks(kernel) + ticks(user),
        exited: ticks(exited) != 0,
    })
}

fn ticks(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

fn cpu_percent(cpu_ticks: u64, elapsed: Duration) -> f32 {
    let cores = std::thread::available_parallelism().map_or(1, usize::from) as f64;
    let available_ticks = elapsed.as_secs_f64() * 10_000_000.0 * cores;
    if available_ticks <= 0.0 {
        return 0.0;
    }
    (cpu_ticks as f64 / available_ticks * 100.0) as f32
}

fn windows_directory() -> String {
    std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string())
}

fn gone(app: &RunningApp) -> DomainError {
    DomainError::UnknownItem { id: app.id.clone() }
}

fn last_error(action: &str) -> DomainError {
    DomainError::CommandFailed {
        command: action.to_string(),
        message: std::io::Error::last_os_error().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};

    use super::*;

    /// Copie de `ping.exe` sous un nom propre au test : hors du dossier Windows, donc non protégée, et
    /// impossible à confondre avec une application de l'utilisateur.
    struct Guinea {
        child: Child,
        id: String,
        _directory: tempfile::TempDir,
    }

    impl Guinea {
        fn start(id: &str) -> Self {
            let directory = tempfile::tempdir().unwrap();
            let executable = directory.path().join(id);
            let source = std::path::Path::new(&windows_directory()).join("System32\\ping.exe");
            std::fs::copy(source, &executable).unwrap();
            let child = Command::new(&executable)
                .args(["-n", "60", "127.0.0.1"])
                .stdout(std::process::Stdio::null())
                .creation_flags(0x0800_0000)
                .spawn()
                .unwrap();
            Self {
                child,
                id: id.to_string(),
                _directory: directory,
            }
        }

        fn app(&self) -> RunningApp {
            snapshot()
                .unwrap()
                .apps
                .into_iter()
                .find(|app| app.id == self.id)
                .expect("the spawned process must be listed")
        }
    }

    impl Drop for Guinea {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    #[test]
    fn usage_is_plausible() {
        let usage = usage().unwrap();
        assert!(usage.total_bytes > 0 && usage.available_bytes <= usage.total_bytes);
    }

    #[test]
    fn the_current_process_and_the_shell_are_protected() {
        let apps = snapshot().unwrap().apps;
        let own_pid = std::process::id();
        let own = apps
            .iter()
            .find(|app| app.processes.iter().any(|process| process.pid == own_pid))
            .unwrap();
        assert_eq!(own.protection, Some(ProtectionReason::WorkspaceGuardian));
        for app in apps.iter().filter(|app| app.id == "explorer.exe") {
            assert!(app.protection.is_some());
            assert!(sleep(app, SleepMode::Light).is_err());
        }
    }

    #[test]
    fn light_sleep_releases_memory_and_leaves_the_process_alive() {
        let guinea = Guinea::start("wgram-sleep-test.exe");
        std::thread::sleep(Duration::from_millis(500));
        let before = guinea.app();
        assert_eq!(before.protection, None);
        sleep(&before, SleepMode::Light).unwrap();
        let after = guinea.app();
        assert!(after.memory_bytes < before.memory_bytes);
        wake(&after, SleepMode::Light).unwrap();
        assert!(is_alive(&before.processes[0]));
    }

    #[test]
    fn a_frozen_process_stops_running_until_it_is_woken() {
        // `-n 3` se termine seul en deux secondes environ : gelé, il doit encore exister après quatre.
        let mut guinea = Guinea::start("wgram-freeze-test.exe");
        guinea.child.kill().unwrap();
        guinea.child.wait().unwrap();
        let executable = guinea._directory.path().join(&guinea.id);
        guinea.child = Command::new(executable)
            .args(["-n", "3", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn()
            .unwrap();
        let app = guinea.app();
        sleep(&app, SleepMode::Freeze).unwrap();
        std::thread::sleep(Duration::from_secs(4));
        assert!(guinea.child.try_wait().unwrap().is_none());
        wake(&app, SleepMode::Freeze).unwrap();
        assert_eq!(wait_for_exit(&app), CloseStatus::Closed);
    }

    #[test]
    fn a_windowless_app_needs_a_forced_close() {
        let guinea = Guinea::start("wgram-close-test.exe");
        let app = guinea.app();
        assert_eq!(close(&app, false).unwrap(), CloseStatus::NoWindow);
        assert!(is_alive(&app.processes[0]));
        assert_eq!(close(&app, true).unwrap(), CloseStatus::Closed);
    }

    #[test]
    fn a_reused_pid_is_never_targeted() {
        let guinea = Guinea::start("wgram-reuse-test.exe");
        let mut app = guinea.app();
        let genuine = app.processes[0];
        app.processes[0].started_at += 1;
        close(&app, true).unwrap();
        assert!(is_alive(&genuine));
    }
}
