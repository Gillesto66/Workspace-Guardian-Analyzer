use serde::{Deserialize, Serialize};

/// Niveau de risque associé à un candidat de nettoyage (docs/04-modele-donnees.md §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    /// Régénérable de façon quasi certaine (ex. `node_modules`, `target`, `.venv`).
    Safe,
    /// Généralement régénérable mais nécessite une vérification humaine (ex. `dist/`).
    Caution,
    /// Ne doit jamais être proposé en sélection groupée automatique.
    Manual,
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
    fn manual_wins_over_caution_and_safe() {
        assert_eq!(
            RiskLevel::Manual.most_restrictive(RiskLevel::Safe),
            RiskLevel::Manual
        );
        assert_eq!(
            RiskLevel::Caution.most_restrictive(RiskLevel::Manual),
            RiskLevel::Manual
        );
    }

    #[test]
    fn caution_wins_over_safe() {
        assert_eq!(
            RiskLevel::Safe.most_restrictive(RiskLevel::Caution),
            RiskLevel::Caution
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
