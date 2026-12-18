//! Ports de la boîte à outils PC (docs/adr/0017-toolkit-pc.md). Découpés par capacité plutôt qu'en un
//! seul trait géant : la CLI `wg size` n'a besoin que de [`DirectorySizePort`], le test d'un Use Case de
//! santé n'a pas à simuler les services Windows.
//!
//! Toute opération d'écriture identifie sa cible par un identifiant issu du catalogue de l'adaptateur,
//! jamais par un chemin ou une commande fournie par l'appelant.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;

use crate::errors::DomainError;
use crate::toolkit::actions::{
    InstalledAppInfo, MaintenanceDescriptor, MaintenanceOutcome, ServiceInfo, ServiceStartMode,
    StartupEntry, TweakChange, TweakRequest, TweakState,
};
use crate::toolkit::directory_size::DirectorySizeReport;
use crate::toolkit::journal::ToolkitJournalEntry;
use crate::toolkit::memory::{CloseStatus, MemoryPolicy, MemorySnapshot, RunningApp, SleepMode};
use crate::toolkit::space::{SpaceReclaimOutcome, SpaceTarget};
use crate::toolkit::system::SystemSnapshot;

#[async_trait]
pub trait SystemInfoPort: Send + Sync {
    async fn snapshot(&self) -> Result<SystemSnapshot, DomainError>;
}

#[async_trait]
pub trait SpaceReclaimPort: Send + Sync {
    /// Mesure chaque cible du catalogue. `include_developer_caches` ajoute les caches de gestionnaires de
    /// paquets (npm, Gradle, NuGet, pip, Cargo…), retéléchargeables mais coûteux à reconstruire.
    async fn measure(
        &self,
        include_developer_caches: bool,
    ) -> Result<Vec<SpaceTarget>, DomainError>;

    /// Vide les cibles demandées. Les cibles qui exigent les droits administrateur sont regroupées par
    /// l'adaptateur en une seule élévation — une seule invite UAC par action utilisateur.
    async fn reclaim(&self, target_ids: &[String])
        -> Result<Vec<SpaceReclaimOutcome>, DomainError>;
}

#[async_trait]
pub trait TweaksPort: Send + Sync {
    async fn list(&self) -> Result<Vec<TweakState>, DomainError>;

    /// Applique un lot de réglages ; les écritures administrateur du lot partagent une seule élévation.
    async fn apply(&self, requests: &[TweakRequest]) -> Result<Vec<TweakChange>, DomainError>;

    /// Réécrit exactement les valeurs capturées dans `restore_data` par un `apply` précédent.
    async fn restore(&self, tweak_id: &str, restore_data: &str) -> Result<(), DomainError>;
}

#[async_trait]
pub trait MaintenancePort: Send + Sync {
    fn catalog(&self) -> Vec<MaintenanceDescriptor>;

    async fn run(&self, action_id: &str) -> Result<MaintenanceOutcome, DomainError>;
}

#[async_trait]
pub trait StartupPort: Send + Sync {
    async fn list(&self) -> Result<Vec<StartupEntry>, DomainError>;

    async fn set_enabled(&self, entry_id: &str, enabled: bool) -> Result<(), DomainError>;
}

#[async_trait]
pub trait InstalledAppsPort: Send + Sync {
    async fn list(&self) -> Result<Vec<InstalledAppInfo>, DomainError>;

    /// Lance le désinstalleur officiel de l'application (qui demande lui-même sa confirmation) — jamais
    /// une suppression de dossier par Workspace Guardian.
    async fn uninstall(&self, app_id: &str) -> Result<(), DomainError>;
}

#[async_trait]
pub trait ServicesPort: Send + Sync {
    async fn list(&self) -> Result<Vec<ServiceInfo>, DomainError>;

    async fn set_start_mode(&self, name: &str, mode: ServiceStartMode) -> Result<(), DomainError>;
}

#[async_trait]
pub trait DirectorySizePort: Send + Sync {
    async fn measure(&self, root: &Path) -> Result<DirectorySizeReport, DomainError>;
}

/// Mémoire vive et applications en cours. Chaque action reçoit l'application telle que mesurée : l'adaptateur
/// n'agit que sur ces processus précis, après avoir revérifié leur identité et leur protection.
#[async_trait]
pub trait MemoryPort: Send + Sync {
    async fn snapshot(&self) -> Result<MemorySnapshot, DomainError>;

    async fn sleep(&self, app: &RunningApp, mode: SleepMode) -> Result<(), DomainError>;

    /// Défait exactement `sleep` avec le même mode. Sans effet sur un processus déjà éveillé.
    async fn wake(&self, app: &RunningApp, mode: SleepMode) -> Result<(), DomainError>;

    /// `force = false` adresse une demande de fermeture normale et n'insiste jamais.
    async fn close(&self, app: &RunningApp, force: bool) -> Result<CloseStatus, DomainError>;
}

pub trait MemoryPolicyPort: Send + Sync {
    fn load(&self) -> Result<MemoryPolicy, DomainError>;

    fn save(&self, policy: &MemoryPolicy) -> Result<(), DomainError>;
}

pub trait ToolkitJournalPort: Send + Sync {
    fn record(&self, entry: &ToolkitJournalEntry) -> Result<(), DomainError>;

    /// Entrées dans l'ordre chronologique d'ajout.
    fn list(&self) -> Result<Vec<ToolkitJournalEntry>, DomainError>;
}

/// Agrégat des ports de la boîte à outils, fourni d'un bloc par l'adaptateur natif
/// (`wg_infra_toolkit::native_ports`) et consommé par `wg_application::use_cases::toolkit::ToolkitUseCases`
/// — un seul câblage partagé par la CLI et l'application desktop.
#[derive(Clone)]
pub struct ToolkitPorts {
    pub system_info: Arc<dyn SystemInfoPort>,
    pub space: Arc<dyn SpaceReclaimPort>,
    pub tweaks: Arc<dyn TweaksPort>,
    pub maintenance: Arc<dyn MaintenancePort>,
    pub startup: Arc<dyn StartupPort>,
    pub apps: Arc<dyn InstalledAppsPort>,
    pub services: Arc<dyn ServicesPort>,
    pub directory_size: Arc<dyn DirectorySizePort>,
    pub memory: Arc<dyn MemoryPort>,
    pub memory_policy: Arc<dyn MemoryPolicyPort>,
    pub journal: Arc<dyn ToolkitJournalPort>,
}
