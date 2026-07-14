//! Use Case de consultation de l'historique (docs/02-architecture.md §7, feature `history`) : encapsule
//! `HistoryRepositoryPort::list` pour que les commandes Tauri/CLI n'accèdent jamais un port directement,
//! cohérence avec les autres Use Cases.

use std::sync::Arc;

use wg_domain::ports::{CleanupHistoryEntry, HistoryFilter, HistoryRepositoryPort};

use crate::errors::ApplicationResult;

pub struct LoadHistoryUseCase {
    history: Arc<dyn HistoryRepositoryPort>,
}

impl LoadHistoryUseCase {
    pub fn new(history: Arc<dyn HistoryRepositoryPort>) -> Self {
        Self { history }
    }

    pub fn execute(&self, filter: HistoryFilter) -> ApplicationResult<Vec<CleanupHistoryEntry>> {
        Ok(self.history.list(&filter)?)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use chrono::Utc;
    use uuid::Uuid;

    use wg_domain::errors::DomainError;
    use wg_domain::value_objects::{FileSize, ScanSessionId};

    use super::*;

    #[derive(Default)]
    struct InMemoryHistory {
        entries: StdMutex<Vec<CleanupHistoryEntry>>,
    }

    impl HistoryRepositoryPort for InMemoryHistory {
        fn record(&self, entry: &CleanupHistoryEntry) -> Result<(), DomainError> {
            self.entries.lock().unwrap().push(entry.clone());
            Ok(())
        }

        fn list(&self, filter: &HistoryFilter) -> Result<Vec<CleanupHistoryEntry>, DomainError> {
            let entries = self.entries.lock().unwrap();
            Ok(match &filter.session_id {
                Some(session_id) => entries
                    .iter()
                    .filter(|entry| &entry.session_id == session_id)
                    .cloned()
                    .collect(),
                None => entries.clone(),
            })
        }
    }

    fn sample_entry(session_id: ScanSessionId) -> CleanupHistoryEntry {
        CleanupHistoryEntry {
            id: Uuid::new_v4(),
            session_id,
            executed_at: Utc::now(),
            dry_run: false,
            items: vec![],
            total_reclaimed: FileSize::ZERO,
            disk_usage_before: FileSize::ZERO,
            disk_usage_after: None,
        }
    }

    #[test]
    fn listing_without_a_filter_returns_every_recorded_entry() {
        let history = Arc::new(InMemoryHistory::default());
        history.record(&sample_entry(ScanSessionId::new())).unwrap();
        history.record(&sample_entry(ScanSessionId::new())).unwrap();

        let use_case = LoadHistoryUseCase::new(history);
        let entries = use_case
            .execute(HistoryFilter::default())
            .expect("execute must succeed");

        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn listing_with_a_session_filter_only_returns_matching_entries() {
        let history = Arc::new(InMemoryHistory::default());
        let wanted_session = ScanSessionId::new();
        history.record(&sample_entry(wanted_session)).unwrap();
        history.record(&sample_entry(ScanSessionId::new())).unwrap();

        let use_case = LoadHistoryUseCase::new(history);
        let entries = use_case
            .execute(HistoryFilter {
                session_id: Some(wanted_session),
            })
            .expect("execute must succeed");

        assert_eq!(entries.len(), 1);
    }
}
