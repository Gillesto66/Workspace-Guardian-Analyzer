//! "Libérer de l'espace" : analyse → prévisualisation → confirmation → suppression → journalisation
//! (CLAUDE.md, section Sécurité). `preview` ne modifie jamais rien ; `execute` n'accepte que des
//! identifiants présents dans une mesure fraîche, refusant tout le lot si l'un d'eux est inconnu.

use std::collections::HashSet;
use std::sync::Arc;

use wg_domain::errors::DomainError;
use wg_domain::ports::{SpaceReclaimPort, ToolkitJournalPort};
use wg_domain::toolkit::journal::{ToolkitJournalEntry, ToolkitOperationKind};
use wg_domain::toolkit::space::{SpaceReclaimOutcome, SpaceTarget};

use super::record;
use crate::errors::ApplicationResult;

pub struct FreeSpaceUseCase {
    space: Arc<dyn SpaceReclaimPort>,
    journal: Arc<dyn ToolkitJournalPort>,
}

impl FreeSpaceUseCase {
    pub fn new(space: Arc<dyn SpaceReclaimPort>, journal: Arc<dyn ToolkitJournalPort>) -> Self {
        Self { space, journal }
    }

    pub async fn preview(
        &self,
        include_developer_caches: bool,
    ) -> ApplicationResult<Vec<SpaceTarget>> {
        Ok(self.space.measure(include_developer_caches).await?)
    }

    pub async fn execute(
        &self,
        target_ids: &[String],
        include_developer_caches: bool,
    ) -> ApplicationResult<Vec<SpaceReclaimOutcome>> {
        let known: HashSet<String> = self
            .space
            .measure(include_developer_caches)
            .await?
            .into_iter()
            .map(|target| target.id)
            .collect();
        if let Some(unknown) = target_ids.iter().find(|id| !known.contains(*id)) {
            return Err(DomainError::UnknownItem {
                id: unknown.clone(),
            }
            .into());
        }

        let mut unique = Vec::with_capacity(target_ids.len());
        for id in target_ids {
            if !unique.contains(id) {
                unique.push(id.clone());
            }
        }
        if unique.is_empty() {
            return Ok(Vec::new());
        }

        let outcomes = self.space.reclaim(&unique).await?;
        for outcome in &outcomes {
            let detail = format!(
                "{} fichier(s) supprimé(s), {} ignoré(s)",
                outcome.deleted_files, outcome.skipped_files
            );
            record(
                &self.journal,
                ToolkitJournalEntry::new(
                    ToolkitOperationKind::SpaceReclaim,
                    &outcome.target_id,
                    detail,
                    outcome.success,
                )
                .with_freed_bytes(outcome.freed_bytes),
            );
        }
        Ok(outcomes)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use wg_domain::toolkit::space::SpaceCategory;
    use wg_domain::value_objects::RiskLevel;

    use super::super::test_support::MemoryJournal;
    use super::*;

    #[derive(Default)]
    struct FakeSpace {
        reclaimed: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl SpaceReclaimPort for FakeSpace {
        async fn measure(&self, _: bool) -> Result<Vec<SpaceTarget>, DomainError> {
            Ok(vec![SpaceTarget {
                id: "user-temp".to_string(),
                category: SpaceCategory::TemporaryFiles,
                label: "Temp".to_string(),
                description: String::new(),
                paths: Vec::new(),
                size_bytes: 10,
                file_count: 1,
                requires_admin: false,
                risk: RiskLevel::Safe,
            }])
        }

        async fn reclaim(&self, ids: &[String]) -> Result<Vec<SpaceReclaimOutcome>, DomainError> {
            if let Ok(mut reclaimed) = self.reclaimed.lock() {
                reclaimed.extend(ids.iter().cloned());
            }
            Ok(ids
                .iter()
                .map(|id| SpaceReclaimOutcome {
                    target_id: id.clone(),
                    freed_bytes: 10,
                    deleted_files: 1,
                    skipped_files: 0,
                    success: true,
                    message: None,
                })
                .collect())
        }
    }

    #[tokio::test]
    async fn rejects_the_whole_batch_when_one_id_is_unknown() {
        let space = Arc::new(FakeSpace::default());
        let journal = Arc::new(MemoryJournal::default());
        let use_case = FreeSpaceUseCase::new(space.clone(), journal.clone());

        let result = use_case
            .execute(&["user-temp".to_string(), "../../etc".to_string()], false)
            .await;

        assert!(result.is_err());
        assert!(space.reclaimed.lock().unwrap().is_empty());
        assert!(journal.snapshot().is_empty());
    }

    #[tokio::test]
    async fn deduplicates_and_journals_every_outcome() {
        let space = Arc::new(FakeSpace::default());
        let journal = Arc::new(MemoryJournal::default());
        let use_case = FreeSpaceUseCase::new(space.clone(), journal.clone());

        let outcomes = use_case
            .execute(&["user-temp".to_string(), "user-temp".to_string()], false)
            .await
            .unwrap();

        assert_eq!(outcomes.len(), 1);
        let entries = journal.snapshot();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].freed_bytes, Some(10));
    }
}
