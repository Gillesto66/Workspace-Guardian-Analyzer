use serde::{Deserialize, Serialize};

/// Niveau de risque associé à un candidat de nettoyage (docs/04-modele-donnees.md §2,
/// docs/adr/0014-risk-level-four-tiers.md). Quatre niveaux, du moins au plus restrictif — l'ordre de
/// déclaration porte l'ordre `Ord` dérivé, utilisé par [`RiskLevel::most_restrictive`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RiskLevel {
    /// Régénérable de façon quasi certaine (ex. `node_modules`, `target`, `.venv`). Pré-sélectionné par
    /// défaut, jamais de revue individuelle requise.
    Safe,
    /// Généralement régénérable mais nécessite une vérification humaine (ex. `dist/`, une archive détectée
    /// par extension). Jamais pré-sélectionné, revue individuelle obligatoire avant suppression.
    ReviewRecommended,
    /// Correspond à une règle personnalisée (Tier 2 WASM ou Custom Cleanup, docs/adr/0009) ou nécessite une
    /// compréhension technique du candidat — jamais assigné par une règle d'écosystème Tier 1 bundlée.
    /// Jamais pré-sélectionné, revue individuelle obligatoire.
    Advanced,
    /// Ne doit jamais être proposé en sélection groupée automatique. Jamais pré-sélectionné, revue
    /// individuelle obligatoire.
    HighRisk,
}

impl RiskLevel {
    /// Résolution de conflit "prudence maximale" (docs/05-moteur-regles.md §5) : le niveau le plus
    /// restrictif l'emporte quand deux cibles résolues pointent vers le même chemin.
    pub fn most_restrictive(self, other: RiskLevel) -> RiskLevel {
        self.max(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_risk_wins_over_every_other_level() {
        assert_eq!(
            RiskLevel::HighRisk.most_restrictive(RiskLevel::Safe),
            RiskLevel::HighRisk
        );
        assert_eq!(
            RiskLevel::ReviewRecommended.most_restrictive(RiskLevel::HighRisk),
            RiskLevel::HighRisk
        );
        assert_eq!(
            RiskLevel::Advanced.most_restrictive(RiskLevel::HighRisk),
            RiskLevel::HighRisk
        );
    }

    #[test]
    fn advanced_wins_over_review_recommended_and_safe() {
        assert_eq!(
            RiskLevel::ReviewRecommended.most_restrictive(RiskLevel::Advanced),
            RiskLevel::Advanced
        );
        assert_eq!(
            RiskLevel::Safe.most_restrictive(RiskLevel::Advanced),
            RiskLevel::Advanced
        );
    }

    #[test]
    fn review_recommended_wins_over_safe() {
        assert_eq!(
            RiskLevel::Safe.most_restrictive(RiskLevel::ReviewRecommended),
            RiskLevel::ReviewRecommended
        );
    }

    #[test]
    fn safe_is_identity_when_combined_with_itself() {
        assert_eq!(
            RiskLevel::Safe.most_restrictive(RiskLevel::Safe),
            RiskLevel::Safe
        );
    }
}
