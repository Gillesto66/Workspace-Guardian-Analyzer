//! Journal des actions de la boîte à outils. Chaque action qui modifie le système (réglage, vidage,
//! maintenance, démarrage, service, désinstallation) y est consignée — succès comme échec — avec, pour
//! les réglages, les valeurs précédentes nécessaires à une restauration exacte.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolkitOperationKind {
    Tweak,
    TweakRestore,
    SpaceReclaim,
    Maintenance,
    Startup,
    Service,
    AppUninstall,
    MemorySleep,
    MemoryFreeze,
    MemoryWake,
    MemoryClose,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolkitJournalEntry {
    pub id: Uuid,
    pub executed_at: DateTime<Utc>,
    pub kind: ToolkitOperationKind,
    pub target_id: String,
    pub detail: String,
    pub success: bool,
    #[serde(default)]
    pub freed_bytes: Option<u64>,
    /// Données opaques de restauration (valeurs précédentes) — présentes uniquement pour `Tweak`.
    #[serde(default)]
    pub restore_data: Option<String>,
}

impl ToolkitJournalEntry {
    pub fn new(kind: ToolkitOperationKind, target_id: &str, detail: String, success: bool) -> Self {
        Self {
            id: Uuid::new_v4(),
            executed_at: Utc::now(),
            kind,
            target_id: target_id.to_string(),
            detail,
            success,
            freed_bytes: None,
            restore_data: None,
        }
    }

    pub fn with_freed_bytes(mut self, freed_bytes: u64) -> Self {
        self.freed_bytes = Some(freed_bytes);
        self
    }

    pub fn with_restore_data(mut self, restore_data: String) -> Self {
        self.restore_data = Some(restore_data);
        self
    }
}

/// Dernière modification restaurable d'un réglage : l'entrée `Tweak` réussie la plus récente, à condition
/// qu'aucune restauration réussie ne lui soit postérieure (sinon la restaurer à nouveau réappliquerait un
/// état déjà annulé).
pub fn latest_restorable<'a>(
    entries: &'a [ToolkitJournalEntry],
    tweak_id: &str,
) -> Option<&'a ToolkitJournalEntry> {
    let relevant = entries
        .iter()
        .filter(|entry| entry.target_id == tweak_id && entry.success)
        .max_by_key(|entry| entry.executed_at)?;
    match relevant.kind {
        ToolkitOperationKind::Tweak if relevant.restore_data.is_some() => Some(relevant),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn entry(kind: ToolkitOperationKind, minutes: i64, success: bool) -> ToolkitJournalEntry {
        let mut entry = ToolkitJournalEntry::new(kind, "show-extensions", String::new(), success);
        entry.executed_at = Utc::now() + Duration::minutes(minutes);
        if kind == ToolkitOperationKind::Tweak {
            entry.restore_data = Some(format!("state-{minutes}"));
        }
        entry
    }

    #[test]
    fn picks_the_latest_successful_tweak() {
        let entries = vec![
            entry(ToolkitOperationKind::Tweak, 1, true),
            entry(ToolkitOperationKind::Tweak, 2, true),
            entry(ToolkitOperationKind::Tweak, 3, false),
        ];
        let latest = latest_restorable(&entries, "show-extensions");
        assert_eq!(
            latest.and_then(|entry| entry.restore_data.as_deref()),
            Some("state-2")
        );
    }

    #[test]
    fn nothing_to_restore_after_a_successful_restore() {
        let entries = vec![
            entry(ToolkitOperationKind::Tweak, 1, true),
            entry(ToolkitOperationKind::TweakRestore, 2, true),
        ];
        assert!(latest_restorable(&entries, "show-extensions").is_none());
    }

    #[test]
    fn unknown_tweak_has_nothing_to_restore() {
        let entries = vec![entry(ToolkitOperationKind::Tweak, 1, true)];
        assert!(latest_restorable(&entries, "other").is_none());
    }
}
