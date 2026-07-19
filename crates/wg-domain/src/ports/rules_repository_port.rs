use crate::entities::RuleFile;
use crate::errors::DomainError;
use crate::rules::RuleSet;

/// Chargement du jeu de règles (docs/05-moteur-regles.md §6). L'implémentation Phase 0
/// (`YamlRulesRepository` minimal, `wg-infra-rules`) ne charge qu'un unique fichier de test ; la fusion
/// bundled + utilisateur avec rechargement à chaud arrive en Phase 2.
pub trait RulesRepositoryPort: Send + Sync {
    fn load_rule_set(&self) -> Result<RuleSet, DomainError>;

    /// Recharge le jeu de règles (après édition utilisateur), sans redémarrer l'application.
    fn reload(&self) -> Result<RuleSet, DomainError>;

    /// Fichiers bruts du répertoire de règles utilisateur (docs/09-roadmap-v2.md Phase 13, docs/adr/0011) —
    /// pour l'export de profil, jamais interprétés/validés ici (contrairement à `load_rule_set`). Méthode
    /// additive à défaut : une implémentation qui ne gère pas de répertoire utilisateur (ex. un futur
    /// adaptateur de test minimal) n'a rien à faire pour rester conforme.
    fn export_user_rule_files(&self) -> Result<Vec<RuleFile>, DomainError> {
        Ok(Vec::new())
    }

    /// Écrit chaque fichier fourni dans le répertoire de règles utilisateur, en écrasant un fichier de même
    /// nom (docs/adr/0011) — l'import d'un profil complet valide l'archive entière avant tout appel ici
    /// (`wg-application::SyncProfileUseCase`), jamais un fichier à la fois sans garde-fou global.
    fn import_user_rule_files(&self, _files: Vec<RuleFile>) -> Result<(), DomainError> {
        Ok(())
    }
}
