//! Ports des capacités propres à Windows, hors Windows : refus explicite (`Unsupported`), jamais un
//! résultat vide qui laisserait croire qu'il n'y a rien à faire.

use async_trait::async_trait;
use wg_domain::errors::DomainError;
use wg_domain::ports::{InstalledAppsPort, MaintenancePort, ServicesPort, StartupPort, TweaksPort};
use wg_domain::toolkit::actions::{
    InstalledAppInfo, MaintenanceDescriptor, MaintenanceOutcome, ServiceInfo, ServiceStartMode,
    StartupEntry, TweakChange, TweakRequest, TweakState,
};

use crate::platform::unsupported;

pub struct NativeTweaks;

#[async_trait]
impl TweaksPort for NativeTweaks {
    async fn list(&self) -> Result<Vec<TweakState>, DomainError> {
        Err(unsupported())
    }

    async fn apply(&self, _: &[TweakRequest]) -> Result<Vec<TweakChange>, DomainError> {
        Err(unsupported())
    }

    async fn restore(&self, _: &str, _: &str) -> Result<(), DomainError> {
        Err(unsupported())
    }
}

pub struct NativeMaintenance;

#[async_trait]
impl MaintenancePort for NativeMaintenance {
    fn catalog(&self) -> Vec<MaintenanceDescriptor> {
        Vec::new()
    }

    async fn run(&self, _: &str) -> Result<MaintenanceOutcome, DomainError> {
        Err(unsupported())
    }
}

pub struct NativeStartup;

#[async_trait]
impl StartupPort for NativeStartup {
    async fn list(&self) -> Result<Vec<StartupEntry>, DomainError> {
        Err(unsupported())
    }

    async fn set_enabled(&self, _: &str, _: bool) -> Result<(), DomainError> {
        Err(unsupported())
    }
}

pub struct NativeApps;

#[async_trait]
impl InstalledAppsPort for NativeApps {
    async fn list(&self) -> Result<Vec<InstalledAppInfo>, DomainError> {
        Err(unsupported())
    }

    async fn uninstall(&self, _: &str) -> Result<(), DomainError> {
        Err(unsupported())
    }
}

pub struct NativeServices;

#[async_trait]
impl ServicesPort for NativeServices {
    async fn list(&self) -> Result<Vec<ServiceInfo>, DomainError> {
        Err(unsupported())
    }

    async fn set_start_mode(&self, _: &str, _: ServiceStartMode) -> Result<(), DomainError> {
        Err(unsupported())
    }
}
