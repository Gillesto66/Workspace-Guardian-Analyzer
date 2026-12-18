//! Use Case d'aperçu/exécution d'une règle Custom Cleanup (V3, docs/adr/0016, docs/11-roadmap-v3.md
//! Phase 7). Parcours dédié, volontairement isolé du pipeline `ScanWorkspaceUseCase`/`RealFileSystem::scan`
//! (Tier 1/2 des écosystèmes) — jamais un risque de régression sur le chemin de scan Developer déjà
//! éprouvé, au prix d'un parcours moins optimisé (`read_dir_shallow` récursif plutôt que
//! `ignore::WalkParallel`), assumé pour ce premier périmètre (mission V3 §10 : "commencer avec un
//! périmètre volontairement limité").

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::SystemTime;

use wg_domain::entities::{
    CandidateKind, CandidateOrigin, CleanupCandidate, CleanupCategory, CustomRule, EntryKind,
};
use wg_domain::ports::{ConfigRepositoryPort, FileSystemPort, VersionControlPort};
use wg_domain::services::custom_rules::matches;
use wg_domain::services::is_system_critical_path;
use wg_domain::services::rules_engine::touches_denylisted_component;
use wg_domain::value_objects::{CandidateId, Confidence, RiskLevel};

use super::version_control_guard::raise_tracked_candidates;
use crate::errors::ApplicationResult;

/// Voir `manage_custom_rules::current_home_dir` — même isolation, même raison (le domaine reste
/// déterministe, `is_system_critical_path` reçoit cette information plutôt que de la lire elle-même).
fn current_home_dir() -> Option<PathBuf> {
    directories::UserDirs::new().map(|dirs| dirs.home_dir().to_path_buf())
}

/// Profondeur maximale du parcours récursif — borne volontaire (jamais un parcours disque non borné),
/// généreuse pour couvrir de vraies arborescences de projet tout en bornant un cycle pathologique.
const MAX_WALK_DEPTH: u32 = 100;

pub struct EvaluateCustomRuleUseCase {
    file_system: Arc<dyn FileSystemPort>,
    config: Arc<dyn ConfigRepositoryPort>,
    version_control: Option<Arc<dyn VersionControlPort>>,
}

impl EvaluateCustomRuleUseCase {
    pub fn new(
        file_system: Arc<dyn FileSystemPort>,
        config: Arc<dyn ConfigRepositoryPort>,
    ) -> Self {
        Self {
            file_system,
            config,
            version_control: None,
        }
    }

    /// Additif (docs/adr/0019) : sans cet appel, le suivi Git n'est pas vérifié.
    pub fn with_version_control(mut self, version_control: Arc<dyn VersionControlPort>) -> Self {
        self.version_control = Some(version_control);
        self
    }

    /// Toujours un aperçu au sens strict : cette méthode ne fait jamais qu'énumérer des candidats,
    /// jamais supprimer quoi que ce soit — la suppression effective passe systématiquement par
    /// `ExecuteCleanupUseCase`, avec revue individuelle obligatoire (`RiskLevel::Advanced`, jamais `Safe`).
    pub async fn execute(&self, rule: &CustomRule) -> ApplicationResult<Vec<CleanupCandidate>> {
        let permanent_exclusions = self
            .config
            .load()?
            .default_scan_options
            .permanent_exclusions;

        let now = SystemTime::now();
        let home_dir = current_home_dir();
        let mut candidates = Vec::new();

        for location in &rule.locations {
            if is_system_critical_path(location, home_dir.as_deref()) {
                // Double garde-fou (déjà refusé à la sauvegarde, `ManageCustomRulesUseCase::save`) : une
                // règle importée/synchronisée depuis un autre poste ne doit jamais être exécutée en
                // aveugle même si elle a contourné la validation au moment de l'écriture.
                continue;
            }
            self.walk(
                location.clone(),
                rule,
                &permanent_exclusions,
                home_dir.as_deref(),
                now,
                0,
                &mut candidates,
            )
            .await?;
        }

        if let Some(version_control) = &self.version_control {
            raise_tracked_candidates(version_control, &mut candidates).await;
        }

        Ok(candidates)
    }

    /// `dir` est pris par valeur (jamais `&Path`) précisément pour permettre l'appel récursif : chaque
    /// `entry.path` énuméré est un `PathBuf` possédé, propre à l'itération courante de la boucle, qui ne
    /// pourrait pas être emprunté avec la même durée de vie `'a` que `self`/`rule`/`candidates`.
    #[allow(clippy::too_many_arguments)]
    fn walk<'a>(
        &'a self,
        dir: PathBuf,
        rule: &'a CustomRule,
        permanent_exclusions: &'a [PathBuf],
        home_dir: Option<&'a Path>,
        now: SystemTime,
        depth: u32,
        candidates: &'a mut Vec<CleanupCandidate>,
    ) -> Pin<Box<dyn Future<Output = ApplicationResult<()>> + Send + 'a>> {
        Box::pin(async move {
            if depth >= MAX_WALK_DEPTH || touches_denylisted_component(&dir) {
                return Ok(());
            }

            let Ok(entries) = self.file_system.read_dir_shallow(&dir).await else {
                // Permission refusée/chemin disparu entre deux appels : ignoré, jamais fatal pour le reste
                // du parcours (même principe que le scan Developer, docs/01 §permission_denied).
                return Ok(());
            };

            for entry in entries {
                if permanent_exclusions
                    .iter()
                    .any(|excluded| entry.path.starts_with(excluded))
                {
                    continue;
                }
                if touches_denylisted_component(&entry.path) {
                    continue;
                }

                match entry.kind {
                    EntryKind::Directory => {
                        if !is_system_critical_path(&entry.path, home_dir) {
                            self.walk(
                                entry.path,
                                rule,
                                permanent_exclusions,
                                home_dir,
                                now,
                                depth + 1,
                                candidates,
                            )
                            .await?;
                        }
                    }
                    EntryKind::Symlink => {
                        // Jamais suivi (docs/01-risques-cas-limites.md §1), cohérent avec le reste du
                        // moteur.
                    }
                    EntryKind::File => {
                        if matches(&entry, rule, now) {
                            candidates.push(CleanupCandidate {
                                id: CandidateId::new(),
                                path: entry.path,
                                kind: CandidateKind::File,
                                size: entry.size,
                                origin: CandidateOrigin::CustomRule {
                                    rule_id: rule.id.clone(),
                                    rule_name: rule.name.clone(),
                                },
                                risk: RiskLevel::Advanced,
                                confidence: Confidence::new(0.7),
                                category: CleanupCategory::Other,
                                last_modified: entry.modified,
                                description: format!(
                                    "Correspond à la règle personnalisée « {} »",
                                    rule.name
                                ),
                                is_excluded_permanently: false,
                                is_favorite: false,
                            });
                        }
                    }
                }
            }

            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use wg_domain::errors::DomainError;
    use wg_domain::ports::AppConfig;
    use wg_testkit::in_memory_fs::InMemoryFileSystem;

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

    fn rule(locations: Vec<PathBuf>) -> CustomRule {
        CustomRule {
            id: "rule-1".to_string(),
            name: "Old logs".to_string(),
            extensions: vec!["log".to_string()],
            min_size_bytes: None,
            min_age_days: None,
            locations,
        }
    }

    #[tokio::test]
    async fn finds_matching_files_recursively_and_classifies_them_as_advanced() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("workspace/app/server.log", 1_000);
        fs.insert_file("workspace/app/nested/deep.log", 1_000);
        fs.insert_file("workspace/app/keep.txt", 1_000);

        let use_case = EvaluateCustomRuleUseCase::new(fs, Arc::new(InMemoryConfig::default()));
        let matches = use_case
            .execute(&rule(vec![PathBuf::from("workspace/app")]))
            .await
            .expect("execute must succeed");

        assert_eq!(matches.len(), 2);
        assert!(matches.iter().all(|c| c.risk == RiskLevel::Advanced));
        assert!(matches
            .iter()
            .all(|c| matches!(&c.origin, CandidateOrigin::CustomRule { rule_id, .. } if rule_id == "rule-1")));
    }

    #[tokio::test]
    async fn a_permanently_excluded_path_is_never_matched() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("workspace/app/excluded/skip.log", 1_000);
        fs.insert_file("workspace/app/kept/keep.log", 1_000);

        let config = Arc::new(InMemoryConfig::default());
        config
            .save(&AppConfig {
                default_scan_options: wg_domain::entities::ScanOptions {
                    permanent_exclusions: vec![PathBuf::from("workspace/app/excluded")],
                    ..Default::default()
                },
                ..Default::default()
            })
            .unwrap();

        let use_case = EvaluateCustomRuleUseCase::new(fs, config);
        let matches = use_case
            .execute(&rule(vec![PathBuf::from("workspace/app")]))
            .await
            .expect("execute must succeed");

        assert_eq!(matches.len(), 1);
        assert!(matches[0].path.ends_with("keep.log"));
    }

    #[tokio::test]
    async fn a_denylisted_component_is_never_descended_into() {
        let fs = Arc::new(InMemoryFileSystem::new());
        fs.insert_file("workspace/app/.git/hooks/pre-commit.log", 1_000);
        fs.insert_file("workspace/app/real.log", 1_000);

        let use_case = EvaluateCustomRuleUseCase::new(fs, Arc::new(InMemoryConfig::default()));
        let matches = use_case
            .execute(&rule(vec![PathBuf::from("workspace/app")]))
            .await
            .expect("execute must succeed");

        assert_eq!(matches.len(), 1);
        assert!(matches[0].path.ends_with("real.log"));
    }
}
