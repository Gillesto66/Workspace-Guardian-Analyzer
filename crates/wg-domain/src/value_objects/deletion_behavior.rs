use serde::{Deserialize, Serialize};

/// Préférence globale de suppression (V3 Axe 4, docs/11-roadmap-v3.md Phase 5) — persistée dans
/// `AppConfig.default_deletion_behavior`. `MoveToTrash` est le défaut, identique au comportement V1/V2
/// (jamais de rupture de compatibilité) : la corbeille est utilisée quand disponible, avec repli
/// automatique vers la suppression définitive uniquement si elle est indisponible pour le chemin concerné.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeletionBehavior {
    #[default]
    MoveToTrash,
    /// L'utilisateur choisit explicitement Trash ou Permanent à chaque nettoyage (écran de confirmation).
    AskEveryTime,
    /// Suppression définitive systématique, jamais de passage par la corbeille — nécessite toujours une
    /// confirmation explicite distincte côté UI (mission V3 §6), jamais un simple bouton ambigu.
    PermanentDelete,
}

/// Stratégie effective d'exécution pour un nettoyage donné (`CleanupRequest.deletion_strategy`) — distincte
/// de `DeletionBehavior` (une préférence) : `None` signifie "aucun choix explicite transmis", auquel cas
/// `ExecuteCleanupUseCase` retombe sur le comportement historique V1/V2 (trash puis repli automatique).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeletionStrategy {
    /// Corbeille exigée explicitement : si indisponible pour un chemin, l'élément échoue proprement
    /// (`CleanupOutcome::Failed`) — jamais un repli silencieux vers la suppression définitive quand
    /// l'utilisateur a explicitement demandé la corbeille.
    MoveToTrash,
    /// Suppression définitive exigée explicitement, quelle que soit la disponibilité de la corbeille.
    PermanentDelete,
}
