//! Ports Windows : chaque appel synchrone (registre, PowerShell, processus) est déporté sur le pool
//! bloquant de Tokio, jamais exécuté sur le runtime async partagé.

use async_trait::async_trait;
use wg_domain::errors::DomainError;
use wg_domain::ports::{
    InstalledAppsPort, MaintenancePort, MemoryPort, ServicesPort, StartupPort, TweaksPort,
};
use wg_domain::toolkit::actions::{
    InstalledAppInfo, MaintenanceDescriptor, MaintenanceOutcome, ServiceInfo, ServiceStartMode,
    StartupEntry, TweakChange, TweakRequest, TweakState,
};
use wg_domain::toolkit::memory::{CloseStatus, MemorySnapshot, RunningApp, SleepMode};

use crate::platform::{apps, maintenance, memory, services, startup, tweaks};

async fn blocking<T, F>(work: F) -> Result<T, DomainError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, DomainError> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| DomainError::Unexpected(error.to_string()))?
}

pub struct NativeTweaks;

#[async_trait]
impl TweaksPort for NativeTweaks {
    async fn list(&self) -> Result<Vec<TweakState>, DomainError> {
        blocking(|| Ok(tweaks::list())).await
    }

    async fn apply(&self, requests: &[TweakRequest]) -> Result<Vec<TweakChange>, DomainError> {
        let requests = requests.to_vec();
        blocking(move || tweaks::apply(&requests)).await
    }

    async fn restore(&self, tweak_id: &str, restore_data: &str) -> Result<(), DomainError> {
        let (tweak_id, restore_data) = (tweak_id.to_string(), restore_data.to_string());
        blocking(move || tweaks::restore(&tweak_id, &restore_data)).await
    }
}

pub struct NativeMaintenance;

#[async_trait]
impl MaintenancePort for NativeMaintenance {
    fn catalog(&self) -> Vec<MaintenanceDescriptor> {
        maintenance::catalog()
    }

    async fn run(&self, action_id: &str) -> Result<MaintenanceOutcome, DomainError> {
        let action_id = action_id.to_string();
        blocking(move || maintenance::run(&action_id)).await
    }
}

pub struct NativeStartup;

#[async_trait]
impl StartupPort for NativeStartup {
    async fn list(&self) -> Result<Vec<StartupEntry>, DomainError> {
        blocking(|| Ok(startup::list())).await
    }

    async fn set_enabled(&self, entry_id: &str, enabled: bool) -> Result<(), DomainError> {
        let entry_id = entry_id.to_string();
        blocking(move || startup::set_enabled(&entry_id, enabled)).await
    }
}

pub struct NativeApps;

#[async_trait]
impl InstalledAppsPort for NativeApps {
    async fn list(&self) -> Result<Vec<InstalledAppInfo>, DomainError> {
        blocking(|| Ok(apps::list())).await
    }

    async fn uninstall(&self, app_id: &str) -> Result<(), DomainError> {
        let app_id = app_id.to_string();
        blocking(move || apps::uninstall(&app_id)).await
    }
}

pub struct NativeServices;

#[async_trait]
impl ServicesPort for NativeServices {
    async fn list(&self) -> Result<Vec<ServiceInfo>, DomainError> {
        blocking(services::list).await
    }

    async fn set_start_mode(&self, name: &str, mode: ServiceStartMode) -> Result<(), DomainError> {
        let name = name.to_string();
        blocking(move || services::set_start_mode(&name, mode)).await
    }
}

pub struct NativeMemory;

#[async_trait]
impl MemoryPort for NativeMemory {
    async fn snapshot(&self) -> Result<MemorySnapshot, DomainError> {
        blocking(memory::snapshot).await
    }

    async fn sleep(&self, app: &RunningApp, mode: SleepMode) -> Result<(), DomainError> {
        let app = app.clone();
        blocking(move || memory::sleep(&app, mode)).await
    }

    async fn wake(&self, app: &RunningApp, mode: SleepMode) -> Result<(), DomainError> {
        let app = app.clone();
        blocking(move || memory::wake(&app, mode)).await
    }

    async fn close(&self, app: &RunningApp, force: bool) -> Result<CloseStatus, DomainError> {
        let app = app.clone();
        blocking(move || memory::close(&app, force)).await
    }
}
