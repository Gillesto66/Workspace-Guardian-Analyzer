//! Réglages réversibles (packs "Accélérer", "Vie privée", "Personnaliser"). Chaque application est
//! journalisée avec les valeurs précédentes ; `restore` rejoue exactement ces valeurs, ce qui annule le
//! réglage même si l'état d'origine n'était ni "activé" ni "désactivé" (valeur absente, valeur tierce).

use std::sync::Arc;

use wg_domain::errors::DomainError;
use wg_domain::ports::{ToolkitJournalPort, TweaksPort};
use wg_domain::toolkit::actions::{ActionPack, TweakChange, TweakRequest, TweakState};
use wg_domain::toolkit::journal::{latest_restorable, ToolkitJournalEntry, ToolkitOperationKind};

use super::record;
use crate::errors::ApplicationResult;

pub struct ManageTweaksUseCase {
    tweaks: Arc<dyn TweaksPort>,
    journal: Arc<dyn ToolkitJournalPort>,
}

impl ManageTweaksUseCase {
    pub fn new(tweaks: Arc<dyn TweaksPort>, journal: Arc<dyn ToolkitJournalPort>) -> Self {
        Self { tweaks, journal }
    }

    pub async fn list(&self, pack: Option<ActionPack>) -> ApplicationResult<Vec<TweakState>> {
        let tweaks = self.tweaks.list().await?;
        Ok(tweaks
            .into_iter()
            .filter(|tweak| pack.is_none_or(|pack| tweak.descriptor.pack == pack))
            .collect())
    }

    pub async fn apply(&self, requests: &[TweakRequest]) -> ApplicationResult<Vec<TweakChange>> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        match self.tweaks.apply(requests).await {
            Ok(changes) => {
                for change in &changes {
                    record(
                        &self.journal,
                        ToolkitJournalEntry::new(
                            ToolkitOperationKind::Tweak,
                            &change.tweak_id,
                            enabled_label(change.enabled).to_string(),
                            true,
                        )
                        .with_restore_data(change.restore_data.clone()),
                    );
                }
                Ok(changes)
            }
            Err(error) => {
                for request in requests {
                    record(
                        &self.journal,
                        ToolkitJournalEntry::new(
                            ToolkitOperationKind::Tweak,
                            &request.tweak_id,
                            error.to_string(),
                            false,
                        ),
                    );
                }
                Err(error.into())
            }
        }
    }

    /// Applique en un lot tous les réglages recommandés du pack qui ne sont pas encore actifs.
    pub async fn apply_recommended(&self, pack: ActionPack) -> ApplicationResult<Vec<TweakChange>> {
        let requests: Vec<TweakRequest> = self
            .list(Some(pack))
            .await?
            .into_iter()
            .filter(|tweak| tweak.descriptor.recommended && !tweak.enabled)
            .map(|tweak| TweakRequest {
                tweak_id: tweak.descriptor.id,
                enabled: true,
            })
            .collect();
        self.apply(&requests).await
    }

    /// Annule la dernière modification réussie du réglage.
    pub async fn restore(&self, tweak_id: &str) -> ApplicationResult<()> {
        let entries = self.journal.list()?;
        let restore_data = latest_restorable(&entries, tweak_id)
            .and_then(|entry| entry.restore_data.clone())
            .ok_or_else(|| DomainError::UnknownItem {
                id: format!("{tweak_id} (aucune modification à annuler)"),
            })?;

        let result = self.tweaks.restore(tweak_id, &restore_data).await;
        record(
            &self.journal,
            ToolkitJournalEntry::new(
                ToolkitOperationKind::TweakRestore,
                tweak_id,
                result
                    .as_ref()
                    .map_or_else(ToString::to_string, |()| "restauré".to_string()),
                result.is_ok(),
            ),
        );
        Ok(result?)
    }
}

fn enabled_label(enabled: bool) -> &'static str {
    if enabled {
        "activé"
    } else {
        "désactivé"
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use wg_domain::toolkit::actions::TweakDescriptor;

    use super::super::test_support::MemoryJournal;
    use super::*;

    #[derive(Default)]
    struct FakeTweaks {
        restored: Mutex<Vec<String>>,
    }

    fn state(id: &str, pack: ActionPack, recommended: bool, enabled: bool) -> TweakState {
        TweakState {
            descriptor: TweakDescriptor {
                id: id.to_string(),
                pack,
                label: id.to_string(),
                description: String::new(),
                requires_admin: false,
                requires_restart: false,
                recommended,
            },
            enabled,
        }
    }

    #[async_trait]
    impl TweaksPort for FakeTweaks {
        async fn list(&self) -> Result<Vec<TweakState>, DomainError> {
            Ok(vec![
                state("ads", ActionPack::Privacy, true, false),
                state("telemetry", ActionPack::Privacy, true, true),
                state("bing", ActionPack::Privacy, false, false),
                state("extensions", ActionPack::Personalize, true, false),
            ])
        }

        async fn apply(&self, requests: &[TweakRequest]) -> Result<Vec<TweakChange>, DomainError> {
            Ok(requests
                .iter()
                .map(|request| TweakChange {
                    tweak_id: request.tweak_id.clone(),
                    enabled: request.enabled,
                    restore_data: format!("previous-{}", request.tweak_id),
                })
                .collect())
        }

        async fn restore(&self, _: &str, restore_data: &str) -> Result<(), DomainError> {
            if let Ok(mut restored) = self.restored.lock() {
                restored.push(restore_data.to_string());
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn recommended_batch_only_contains_inactive_recommended_tweaks_of_the_pack() {
        let journal = Arc::new(MemoryJournal::default());
        let use_case = ManageTweaksUseCase::new(Arc::new(FakeTweaks::default()), journal.clone());

        let changes = use_case
            .apply_recommended(ActionPack::Privacy)
            .await
            .unwrap();

        let ids: Vec<&str> = changes
            .iter()
            .map(|change| change.tweak_id.as_str())
            .collect();
        assert_eq!(ids, vec!["ads"]);
        assert_eq!(journal.snapshot().len(), 1);
    }

    #[tokio::test]
    async fn restore_replays_the_journaled_previous_values_once() {
        let tweaks = Arc::new(FakeTweaks::default());
        let journal = Arc::new(MemoryJournal::default());
        let use_case = ManageTweaksUseCase::new(tweaks.clone(), journal.clone());

        use_case
            .apply(&[TweakRequest {
                tweak_id: "ads".to_string(),
                enabled: true,
            }])
            .await
            .unwrap();
        use_case.restore("ads").await.unwrap();

        assert_eq!(*tweaks.restored.lock().unwrap(), vec!["previous-ads"]);
        assert!(use_case.restore("ads").await.is_err());
    }
}
