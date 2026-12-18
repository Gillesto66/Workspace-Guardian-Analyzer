//! Moteur de matching des règles d'écosystème (docs/05-moteur-regles.md §4-5). Logique pure : ne fait
//! jamais d'I/O, consomme uniquement les entrées déjà lues par l'appelant (`FileSystemPort`), une seule
//! passe `readdir` par dossier, pas un `stat` par règle.

use std::path::{Path, PathBuf};

use globset::{Glob, GlobMatcher};

use crate::entities::EntryInfo;
use crate::rules::{CleanupTarget, EcosystemRule, RuleSet};

/// Garde-fous non désactivables, appliqués après résolution des cibles de toutes les règles (bundled et
/// utilisateur) — aucune règle, quelle que soit sa source, ne peut jamais faire apparaître l'un de ces
/// noms comme cible de nettoyage (docs/05-moteur-regles.md §4).
pub const HARD_DENYLIST: &[&str] = &[".git", ".hg", ".svn", ".jj", ".ssh", ".gnupg"];

pub fn is_denied_name(name: &str) -> bool {
    HARD_DENYLIST.contains(&name)
}

/// Vrai si un composant quelconque du chemin correspond au `HARD_DENYLIST` (pas seulement le dernier),
/// pour couvrir un pattern de cible qui inclurait un sous-chemin (ex. `"vendor/.git"`).
pub fn touches_denylisted_component(path: &Path) -> bool {
    path.components()
        .any(|component| is_denied_name(&component.as_os_str().to_string_lossy()))
}

/// Format d'identifiant partagé par les clés de fusion du moteur de règles : un id d'écosystème Tier 1
/// (`wg-infra-rules::yaml_loader`) et un id de plugin Tier 2 (`wg-plugin-wasm`, docs/adr/0009) suivent la
/// même contrainte (`^[a-z][a-z0-9_]*$`), centralisée ici pour éviter de dupliquer ce prédicat dans deux
/// crates d'infrastructure.
pub fn is_valid_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        }
        _ => false,
    }
}

/// Correspondance d'un dossier avec un écosystème : le trigger a été trouvé, les cibles associées
/// (déjà expurgées de tout `HARD_DENYLIST`) restent à résoudre par l'appelant contre les entrées
/// réellement présentes sur le disque (un target ne devient un candidat que s'il existe réellement).
#[derive(Debug, Clone)]
pub struct EcosystemMatch {
    pub ecosystem_id: String,
    pub root: PathBuf,
    pub trigger_file: PathBuf,
    pub targets: Vec<CleanupTarget>,
}

/// Détermine à quel(s) écosystème(s) un dossier appartient (docs/05-moteur-regles.md §5). Un dossier
/// peut matcher plusieurs écosystèmes simultanément (monorepo Node+Rust) — chaque `EcosystemMatch` est
/// indépendant, cumulatif (docs/01-risques-cas-limites.md §5).
///
/// Compile les déclencheurs à chaque appel : un parcours qui visite de nombreux dossiers utilise
/// [`EcosystemMatcher`], compilé une seule fois.
pub fn match_directory(
    dir: &Path,
    entries: &[EntryInfo],
    rule_set: &RuleSet,
) -> Vec<EcosystemMatch> {
    EcosystemMatcher::new(rule_set).match_directory(dir, entries)
}

/// Règles d'écosystème prêtes à être appliquées à chaque dossier d'un parcours : globs des déclencheurs
/// compilés et cibles déjà expurgées du `HARD_DENYLIST`.
///
/// Pourquoi : compiler un glob coûte environ 50 µs (construction d'une expression régulière). Le faire
/// pour chaque dossier et chaque déclencheur dominait le temps CPU du scan (17 déclencheurs × 7 000
/// dossiers ≈ 120 000 compilations). Le résultat est identique à [`match_directory`] : même ordre des
/// écosystèmes, même priorité des déclencheurs, un glob invalide est ignoré comme avant.
#[derive(Debug, Clone)]
pub struct EcosystemMatcher {
    ecosystems: Vec<CompiledEcosystem>,
}

#[derive(Debug, Clone)]
struct CompiledEcosystem {
    ecosystem_id: String,
    triggers: Vec<GlobMatcher>,
    targets: Vec<CleanupTarget>,
}

impl EcosystemMatcher {
    pub fn new(rule_set: &RuleSet) -> Self {
        let ecosystems = rule_set
            .ecosystems
            .iter()
            .filter_map(compile_ecosystem)
            .collect();
        Self { ecosystems }
    }

    /// Vrai si aucune règle ne peut jamais correspondre : le parcours peut alors éviter le `readdir`
    /// supplémentaire de chaque dossier.
    pub fn is_empty(&self) -> bool {
        self.ecosystems.is_empty()
    }

    /// Détermine à quel(s) écosystème(s) un dossier appartient — voir [`match_directory`].
    pub fn match_directory(&self, dir: &Path, entries: &[EntryInfo]) -> Vec<EcosystemMatch> {
        self.ecosystems
            .iter()
            .filter_map(|ecosystem| {
                let trigger_entry = ecosystem.triggers.iter().find_map(|matcher| {
                    entries.iter().find(|entry| matcher.is_match(&entry.name))
                })?;
                Some(EcosystemMatch {
                    ecosystem_id: ecosystem.ecosystem_id.clone(),
                    root: dir.to_path_buf(),
                    trigger_file: trigger_entry.path.clone(),
                    targets: ecosystem.targets.clone(),
                })
            })
            .collect()
    }
}

/// `None` pour un écosystème sans aucune cible autorisée : il ne pourrait jamais produire de
/// correspondance.
fn compile_ecosystem(ecosystem: &EcosystemRule) -> Option<CompiledEcosystem> {
    let targets: Vec<CleanupTarget> = ecosystem
        .targets
        .iter()
        .filter(|target| !touches_denylisted_component(Path::new(&target.pattern)))
        .cloned()
        .collect();

    if targets.is_empty() {
        return None;
    }

    let triggers = ecosystem
        .triggers
        .iter()
        .filter_map(|trigger| Glob::new(&trigger.file).ok())
        .map(|glob| glob.compile_matcher())
        .collect();

    Some(CompiledEcosystem {
        ecosystem_id: ecosystem.ecosystem.id.clone(),
        triggers,
        targets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{CandidateKind, CleanupCategory, EntryKind};
    use crate::rules::{EcosystemDescriptor, TriggerFile};
    use crate::value_objects::{FileSize, RiskLevel};

    fn entry(name: &str, kind: EntryKind) -> EntryInfo {
        EntryInfo {
            name: name.to_string(),
            path: PathBuf::from(name),
            kind,
            size: FileSize::ZERO,
            modified: std::time::SystemTime::now(),
        }
    }

    fn rule_set_with(ecosystems: Vec<EcosystemRule>) -> RuleSet {
        RuleSet {
            ecosystems,
            ..Default::default()
        }
    }

    fn rule_with_target(id: &str, trigger: &str, target_pattern: &str) -> EcosystemRule {
        EcosystemRule {
            ecosystem: EcosystemDescriptor {
                id: id.to_string(),
                name: id.to_string(),
                version: 1,
            },
            triggers: vec![TriggerFile {
                file: trigger.to_string(),
            }],
            targets: vec![CleanupTarget {
                id: "target".into(),
                pattern: target_pattern.into(),
                kind: CandidateKind::Directory,
                risk: RiskLevel::Safe,
                category: CleanupCategory::Dependencies,
                description: "test target".into(),
            }],
        }
    }

    #[test]
    fn matches_single_trigger_to_its_targets() {
        let rule_set = rule_set_with(vec![rule_with_target(
            "nodejs",
            "package.json",
            "node_modules",
        )]);
        let entries = vec![
            entry("package.json", EntryKind::File),
            entry("node_modules", EntryKind::Directory),
        ];

        let matches = match_directory(Path::new("/workspace/app"), &entries, &rule_set);

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].ecosystem_id, "nodejs");
        assert_eq!(matches[0].targets.len(), 1);
    }

    #[test]
    fn no_match_when_trigger_is_absent() {
        let rule_set = rule_set_with(vec![rule_with_target(
            "nodejs",
            "package.json",
            "node_modules",
        )]);
        let entries = vec![entry("readme.md", EntryKind::File)];

        assert!(match_directory(Path::new("/workspace/app"), &entries, &rule_set).is_empty());
    }

    #[test]
    fn matches_cumulate_across_multiple_ecosystems_in_a_monorepo() {
        let rule_set = rule_set_with(vec![
            rule_with_target("nodejs", "package.json", "node_modules"),
            rule_with_target("rust", "Cargo.toml", "target"),
        ]);
        let entries = vec![
            entry("package.json", EntryKind::File),
            entry("Cargo.toml", EntryKind::File),
        ];

        let matches = match_directory(Path::new("/workspace/tauri-app"), &entries, &rule_set);

        assert_eq!(matches.len(), 2);
    }

    #[test]
    fn denylist_cannot_be_overridden() {
        let malicious_rule = rule_with_target("evil", "trigger.txt", ".git");
        let rule_set = rule_set_with(vec![malicious_rule]);
        let entries = vec![
            entry("trigger.txt", EntryKind::File),
            entry(".git", EntryKind::Directory),
        ];

        let matches = match_directory(Path::new("/workspace/app"), &entries, &rule_set);

        assert!(
            matches.is_empty(),
            "a rule targeting .git must never produce an exploitable match"
        );
    }

    #[test]
    fn denylist_check_applies_to_any_path_component() {
        let sneaky_rule = rule_with_target("evil", "trigger.txt", "nested/.ssh");
        let rule_set = rule_set_with(vec![sneaky_rule]);
        let entries = vec![entry("trigger.txt", EntryKind::File)];

        assert!(match_directory(Path::new("/workspace/app"), &entries, &rule_set).is_empty());
    }

    #[test]
    fn glob_trigger_pattern_matches_dotnet_style_project_files() {
        let rule_set = rule_set_with(vec![rule_with_target("dotnet", "*.csproj", "bin")]);
        let entries = vec![entry("MyApp.csproj", EntryKind::File)];

        assert_eq!(
            match_directory(Path::new("/workspace/app"), &entries, &rule_set).len(),
            1
        );
    }
}
