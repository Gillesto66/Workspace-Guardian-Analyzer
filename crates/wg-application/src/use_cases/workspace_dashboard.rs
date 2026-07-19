//! Use Case du tableau de bord multi-workspace (docs/09-roadmap-v2.md Phase 15, docs/adr/0013) : compose
//! `ConfigRepositoryPort::load` (favoris) et `HistoryRepositoryPort::list` (historique déjà persisté), puis
//! délègue l'agrégation pure à `wg_domain::services::summarize_workspaces`. Ne prend jamais
//! `FileSystemPort`/`TrashPort` — aucun scan ni aucune opération de fichiers n'est donc possible depuis ce
//! Use Case, par construction, pas seulement par convention à l'exécution.

use std::sync::Arc;

use wg_domain::ports::{ConfigRepositoryPort, HistoryFilter, HistoryRepositoryPort};
use wg_domain::services::{summarize_workspaces, WorkspaceSummary};

use crate::errors::ApplicationResult;

/// Nombre de points conservés dans la tendance de chaque racine (docs/adr/0013) — borne la réponse
/// indépendamment du nombre total d'exécutions historisées, même principe que le Top-N de
/// `ScanAggregator`.
const TREND_WINDOW: usize = 10;

pub struct WorkspaceDashboardUseCase {
    config: Arc<dyn ConfigRepositoryPort>,
    history: Arc<dyn HistoryRepositoryPort>,
}

impl WorkspaceDashboardUseCase {
    pub fn new(
        config: Arc<dyn ConfigRepositoryPort>,
        history: Arc<dyn HistoryRepositoryPort>,
    ) -> Self {
        Self { config, history }
    }

    pub fn execute(&self) -> ApplicationResult<Vec<WorkspaceSummary>> {
        let favorites = self.config.load()?.favorites;
        let history = self.history.list(&HistoryFilter::default())?;
        Ok(summarize_workspaces(&favorites, &history, TREND_WINDOW))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex as StdMutex;

    use chrono::Utc;
    use uuid::Uuid;

    use wg_domain::entities::CandidateOrigin;
    use wg_domain::errors::DomainError;
    use wg_domain::ports::{AppConfig, CleanupHistoryItem, CleanupOutcome};
    use wg_domain::value_objects::{FileSize, ScanSessionId};

    use super::*;

    #[derive(Default)]
    struct InMemoryConfig {
        config: StdMutex<AppConfig>,
    }

    impl ConfigRepositoryPort for InMemoryConfig {
        fn load(&self) -> Result<AppConfig, DomainError> {
            Ok(self.config.lock().unwrap().clone())
        }
        fn save(&self, config: &AppConfig) -> Result<(), DomainError> {
            *self.config.lock().unwrap() = config.clone();
            Ok(())
        }
    }

    #[derive(Default)]
    struct InMemoryHistory {
        entries: StdMutex<Vec<wg_domain::ports::CleanupHistoryEntry>>,
    }

    impl HistoryRepositoryPort for InMemoryHistory {
        fn record(&self, entry: &wg_domain::ports::CleanupHistoryEntry) -> Result<(), DomainError> {
            self.entries.lock().unwrap().push(entry.clone());
            Ok(())
        }
        fn list(
            &self,
            _filter: &HistoryFilter,
        ) -> Result<Vec<wg_domain::ports::CleanupHistoryEntry>, DomainError> {
            Ok(self.entries.lock().unwrap().clone())
        }
    }

    #[test]
    fn a_favorite_root_with_history_is_summarized_from_config_and_history_only() {
        let config = Arc::new(InMemoryConfig::default());
        config.config.lock().unwrap().favorites = vec![PathBuf::from("/workspace/demo")];

        let history = Arc::new(InMemoryHistory::default());
        history
            .record(&wg_domain::ports::CleanupHistoryEntry {
                id: Uuid::new_v4(),
                session_id: ScanSessionId::new(),
                executed_at: Utc::now(),
                dry_run: false,
                items: vec![CleanupHistoryItem {
                    path: PathBuf::from("/workspace/demo/node_modules"),
                    size: FileSize::bytes(1_000),
                    origin: CandidateOrigin::RawSizeAggregate,
                    outcome: CleanupOutcome::MovedToTrash,
                }],
                total_reclaimed: FileSize::bytes(1_000),
                disk_usage_before: FileSize::bytes(1_000),
                disk_usage_after: None,
            })
            .unwrap();

        let use_case = WorkspaceDashboardUseCase::new(config, history);
        let summaries = use_case.execute().expect("execute must succeed");

        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].root, PathBuf::from("/workspace/demo"));
        assert_eq!(summaries[0].reclaimed_bytes, 1_000);
        assert!(summaries[0].last_activity_at.is_some());
    }

    #[test]
    fn a_favorite_root_without_any_history_yields_an_explicit_empty_summary_not_a_panic() {
        let config = Arc::new(InMemoryConfig::default());
        config.config.lock().unwrap().favorites = vec![PathBuf::from("/workspace/untouched")];

        let use_case = WorkspaceDashboardUseCase::new(config, Arc::new(InMemoryHistory::default()));
        let summaries = use_case
            .execute()
            .expect("execute must succeed even with no history at all");

        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].last_activity_at, None);
        assert!(summaries[0].trend.is_empty());
    }

    #[test]
    fn no_favorites_at_all_yields_an_empty_list_not_an_error() {
        let use_case = WorkspaceDashboardUseCase::new(
            Arc::new(InMemoryConfig::default()),
            Arc::new(InMemoryHistory::default()),
        );
        let summaries = use_case.execute().expect("execute must succeed");
        assert!(summaries.is_empty());
    }
}
