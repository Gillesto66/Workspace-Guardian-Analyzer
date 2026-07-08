use crate::errors::DomainError;
use crate::rules::RuleSet;

/// Chargement du jeu de règles (docs/05-moteur-regles.md §6). L'implémentation Phase 0
/// (`YamlRulesRepository` minimal, `wg-infra-rules`) ne charge qu'un unique fichier de test ; la fusion
/// bundled + utilisateur avec rechargement à chaud arrive en Phase 2.
pub trait RulesRepositoryPort: Send + Sync {
    fn load_rule_set(&self) -> Result<RuleSet, DomainError>;

    /// Recharge le jeu de règles (après édition utilisateur), sans redémarrer l'application.
    fn reload(&self) -> Result<RuleSet, DomainError>;
}
