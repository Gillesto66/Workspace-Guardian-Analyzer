//! Catalogue des actions de la boîte à outils, regroupées en packs d'intention.
//!
//! Les descripteurs portent un libellé et une description en français : ils jouent le même rôle que les
//! descriptions des règles d'écosystème YAML (source unique, lisible en CLI). Le frontend les traduit par
//! identifiant (`toolkit.items.<id>`) et retombe sur ces textes si une traduction manque.

use serde::{Deserialize, Serialize};

/// Pack d'actions : une intention utilisateur, jamais une technique ("Accélérer mon PC", pas "Registre").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionPack {
    CheckHealth,
    FreeSpace,
    FreeMemory,
    SpeedUp,
    Privacy,
    Repair,
    Personalize,
    Apps,
}

impl ActionPack {
    pub const ALL: [ActionPack; 8] = [
        ActionPack::CheckHealth,
        ActionPack::FreeSpace,
        ActionPack::FreeMemory,
        ActionPack::SpeedUp,
        ActionPack::Privacy,
        ActionPack::Repair,
        ActionPack::Personalize,
        ActionPack::Apps,
    ];

    /// Identifiant stable utilisé par la CLI (`wg tweak list --pack privacy`).
    pub fn slug(self) -> &'static str {
        match self {
            ActionPack::CheckHealth => "check-health",
            ActionPack::FreeSpace => "free-space",
            ActionPack::FreeMemory => "free-memory",
            ActionPack::SpeedUp => "speed-up",
            ActionPack::Privacy => "privacy",
            ActionPack::Repair => "repair",
            ActionPack::Personalize => "personalize",
            ActionPack::Apps => "apps",
        }
    }

    pub fn from_slug(slug: &str) -> Option<ActionPack> {
        ActionPack::ALL.into_iter().find(|pack| pack.slug() == slug)
    }
}

/// Réglage réversible (bascule activé/désactivé) d'un pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakDescriptor {
    pub id: String,
    pub pack: ActionPack,
    pub label: String,
    pub description: String,
    pub requires_admin: bool,
    pub requires_restart: bool,
    /// Proposé par l'action groupée "Appliquer les réglages recommandés" du pack.
    pub recommended: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakState {
    #[serde(flatten)]
    pub descriptor: TweakDescriptor,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakRequest {
    pub tweak_id: String,
    pub enabled: bool,
}

/// Résultat de l'application d'un réglage. `restore_data` est opaque pour le domaine (valeurs
/// précédentes sérialisées par l'adaptateur) : elle est journalisée pour permettre une restauration exacte,
/// pas seulement l'inverse logique du réglage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakChange {
    pub tweak_id: String,
    pub enabled: bool,
    pub restore_data: String,
}

/// Opération de maintenance ponctuelle (réparation, plan d'alimentation, point de restauration…).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaintenanceDescriptor {
    pub id: String,
    pub pack: ActionPack,
    pub label: String,
    pub description: String,
    pub requires_admin: bool,
    pub requires_restart: bool,
    pub estimated_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaintenanceOutcome {
    pub id: String,
    pub success: bool,
    pub exit_code: Option<i32>,
    /// Sortie de la commande, tronquée (voir [`truncate_output`]).
    pub output: String,
    pub duration_ms: u64,
}

/// Taille maximale conservée d'une sortie de commande : `sfc`/`DISM` produisent des barres de progression
/// de plusieurs milliers de lignes, seule la fin (le verdict) est utile à l'utilisateur.
pub const MAX_OUTPUT_CHARS: usize = 4000;

/// Conserve la fin de la sortie, à une frontière de caractère valide.
pub fn truncate_output(output: &str) -> String {
    let trimmed = output.trim();
    let total = trimmed.chars().count();
    if total <= MAX_OUTPUT_CHARS {
        return trimmed.to_string();
    }
    let tail: String = trimmed.chars().skip(total - MAX_OUTPUT_CHARS).collect();
    format!("…{tail}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartupScope {
    CurrentUser,
    AllUsers,
    StartupFolder,
}

/// Programme lancé à l'ouverture de session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub scope: StartupScope,
    pub enabled: bool,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppKind {
    Desktop,
    Store,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAppInfo {
    pub id: String,
    pub name: String,
    pub kind: AppKind,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub estimated_size_bytes: Option<u64>,
    pub install_date: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceStatus {
    Running,
    Stopped,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceStartMode {
    Automatic,
    Manual,
    Disabled,
    Other,
}

impl ServiceStartMode {
    pub fn from_slug(slug: &str) -> Option<ServiceStartMode> {
        match slug {
            "automatic" | "auto" => Some(ServiceStartMode::Automatic),
            "manual" => Some(ServiceStartMode::Manual),
            "disabled" => Some(ServiceStartMode::Disabled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub status: ServiceStatus,
    pub start_mode: ServiceStartMode,
    /// Service de la liste blanche "désactivable sans risque" (télémétrie, Xbox, fax…). Les autres
    /// services sont affichés en lecture seule par l'interface épurée.
    pub optional: bool,
    pub hint: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pack_round_trips_through_its_slug() {
        for pack in ActionPack::ALL {
            assert_eq!(ActionPack::from_slug(pack.slug()), Some(pack));
        }
    }

    #[test]
    fn short_output_is_kept_verbatim() {
        assert_eq!(truncate_output("  ok \n"), "ok");
    }

    #[test]
    fn long_output_keeps_only_the_verdict_at_the_end() {
        let long = format!("{}VERDICT", "x".repeat(MAX_OUTPUT_CHARS * 2));
        let truncated = truncate_output(&long);
        assert!(truncated.ends_with("VERDICT"));
        assert_eq!(truncated.chars().count(), MAX_OUTPUT_CHARS + 1);
    }

    #[test]
    fn start_mode_accepts_cli_spellings() {
        assert_eq!(
            ServiceStartMode::from_slug("auto"),
            Some(ServiceStartMode::Automatic)
        );
        assert_eq!(ServiceStartMode::from_slug("boot"), None);
    }
}
