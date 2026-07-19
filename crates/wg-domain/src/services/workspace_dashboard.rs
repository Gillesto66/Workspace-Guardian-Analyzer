//! Agrégation pure pour le tableau de bord multi-workspace (docs/09-roadmap-v2.md Phase 15,
//! docs/adr/0013) : aucune E/S, construite exclusivement à partir de données déjà en mémoire
//! (`CleanupHistoryEntry` chargées par `HistoryRepositoryPort::list`, favoris déjà chargés). Aucun
//! `ScanSession` n'est jamais persisté (docs/adr/0013) — seule une exécution de nettoyage réellement
//! effectuée (dry-run compris) laisse une trace exploitable ici.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ports::CleanupHistoryEntry;
use std::path::{Path, PathBuf};

/// Un point de tendance : l'état d'une entrée d'historique touchant une racine donnée, dans l'ordre
/// chronologique (le plus ancien en premier). `Serialize`/`Deserialize` comme les autres types du domaine
/// qui traversent la frontière Tauri (`CleanupHistoryEntry`, `ScanStats`, etc.) — retourné tel quel par la
/// commande Tauri, jamais remappé dans un DTO séparé.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrendPoint {
    pub at: DateTime<Utc>,
    pub detected_bytes: u64,
    pub reclaimed_bytes: u64,
}

/// Résumé d'une racine favorite (docs/adr/0013) : `last_activity_at: None` et `trend` vide signifient
/// "aucune entrée d'historique ne touche encore cette racine" — jamais une erreur, un état d'affichage
/// légitime (jalon mesurable explicite de la Phase 15).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceSummary {
    pub root: PathBuf,
    pub last_activity_at: Option<DateTime<Utc>>,
    /// Espace détecté comme récupérable lors du dernier nettoyage exécuté sur cette racine
    /// (`disk_usage_before` de l'entrée la plus récente) — pas nécessairement tout réclamé avec succès.
    pub detected_bytes: u64,
    /// Espace effectivement réclamé lors du dernier nettoyage exécuté sur cette racine
    /// (`total_reclaimed` de l'entrée la plus récente).
    pub reclaimed_bytes: u64,
    /// Les `trend_window` dernières entrées touchant cette racine, du plus ancien au plus récent.
    pub trend: Vec<TrendPoint>,
}

/// Regroupe l'historique par racine favorite : une entrée "touche" une racine si l'un de ses éléments a un
/// chemin sous cette racine (`Path::starts_with`) — aucune entrée ne porte de champ racine explicite
/// (docs/adr/0013), c'est la seule attribution possible avec les données existantes. Une racine sans
/// entrée correspondante produit un résumé vide plutôt que d'être omise, pour que l'appelant affiche un
/// état vide explicite (jamais une absence silencieuse).
pub fn summarize_workspaces(
    favorites: &[PathBuf],
    history: &[CleanupHistoryEntry],
    trend_window: usize,
) -> Vec<WorkspaceSummary> {
    favorites
        .iter()
        .map(|root| summarize_one(root, history, trend_window))
        .collect()
}

fn summarize_one(
    root: &Path,
    history: &[CleanupHistoryEntry],
    trend_window: usize,
) -> WorkspaceSummary {
    let mut matching: Vec<&CleanupHistoryEntry> = history
        .iter()
        .filter(|entry| entry.items.iter().any(|item| item.path.starts_with(root)))
        .collect();
    matching.sort_by_key(|entry| entry.executed_at);

    let trend: Vec<TrendPoint> = matching
        .iter()
        .rev()
        .take(trend_window)
        .rev()
        .map(|entry| TrendPoint {
            at: entry.executed_at,
            detected_bytes: entry.disk_usage_before.0,
            reclaimed_bytes: entry.total_reclaimed.0,
        })
        .collect();

    let most_recent = matching.last();
    WorkspaceSummary {
        root: root.to_path_buf(),
        last_activity_at: most_recent.map(|entry| entry.executed_at),
        detected_bytes: most_recent.map_or(0, |entry| entry.disk_usage_before.0),
        reclaimed_bytes: most_recent.map_or(0, |entry| entry.total_reclaimed.0),
        trend,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::CandidateOrigin;
    use crate::ports::{CleanupHistoryItem, CleanupOutcome};
    use crate::value_objects::{FileSize, ScanSessionId};
    use uuid::Uuid;

    fn entry(
        root: &str,
        item_path: &str,
        executed_at: DateTime<Utc>,
        detected: u64,
        reclaimed: u64,
    ) -> CleanupHistoryEntry {
        CleanupHistoryEntry {
            id: Uuid::new_v4(),
            session_id: ScanSessionId::new(),
            executed_at,
            dry_run: false,
            items: vec![CleanupHistoryItem {
                path: PathBuf::from(root).join(item_path),
                size: FileSize::bytes(detected),
                origin: CandidateOrigin::RawSizeAggregate,
                outcome: CleanupOutcome::MovedToTrash,
            }],
            total_reclaimed: FileSize::bytes(reclaimed),
            disk_usage_before: FileSize::bytes(detected),
            disk_usage_after: None,
        }
    }

    fn at(seconds_from_epoch: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(seconds_from_epoch, 0).expect("valid timestamp")
    }

    #[test]
    fn a_favorite_without_any_matching_history_gets_an_explicit_empty_summary() {
        let favorites = vec![PathBuf::from("/workspace/never-cleaned")];
        let summaries = summarize_workspaces(&favorites, &[], 5);

        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].root, PathBuf::from("/workspace/never-cleaned"));
        assert_eq!(summaries[0].last_activity_at, None);
        assert_eq!(summaries[0].detected_bytes, 0);
        assert_eq!(summaries[0].reclaimed_bytes, 0);
        assert!(summaries[0].trend.is_empty());
    }

    #[test]
    fn the_most_recent_entry_drives_the_headline_numbers_not_the_first() {
        let history = vec![
            entry("/workspace/demo", "old.bin", at(100), 1_000, 500),
            entry("/workspace/demo", "new.bin", at(200), 2_000, 1_500),
        ];
        let favorites = vec![PathBuf::from("/workspace/demo")];

        let summaries = summarize_workspaces(&favorites, &history, 5);

        assert_eq!(summaries[0].last_activity_at, Some(at(200)));
        assert_eq!(summaries[0].detected_bytes, 2_000);
        assert_eq!(summaries[0].reclaimed_bytes, 1_500);
    }

    #[test]
    fn entries_under_other_roots_never_attribute_to_an_unrelated_favorite() {
        let history = vec![entry(
            "/workspace/other-project",
            "x.bin",
            at(100),
            999,
            999,
        )];
        let favorites = vec![PathBuf::from("/workspace/demo")];

        let summaries = summarize_workspaces(&favorites, &history, 5);

        assert_eq!(summaries[0].last_activity_at, None);
    }

    #[test]
    fn the_trend_keeps_only_the_last_n_entries_oldest_first() {
        let history = vec![
            entry("/workspace/demo", "a.bin", at(100), 1, 1),
            entry("/workspace/demo", "b.bin", at(200), 2, 2),
            entry("/workspace/demo", "c.bin", at(300), 3, 3),
        ];
        let favorites = vec![PathBuf::from("/workspace/demo")];

        let summaries = summarize_workspaces(&favorites, &history, 2);

        assert_eq!(summaries[0].trend.len(), 2);
        assert_eq!(summaries[0].trend[0].at, at(200));
        assert_eq!(summaries[0].trend[1].at, at(300));
    }

    #[test]
    fn multiple_favorites_are_each_summarized_independently() {
        let history = vec![
            entry("/workspace/a", "x.bin", at(100), 10, 10),
            entry("/workspace/b", "y.bin", at(200), 20, 20),
        ];
        let favorites = vec![PathBuf::from("/workspace/a"), PathBuf::from("/workspace/b")];

        let summaries = summarize_workspaces(&favorites, &history, 5);

        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].detected_bytes, 10);
        assert_eq!(summaries[1].detected_bytes, 20);
    }
}
