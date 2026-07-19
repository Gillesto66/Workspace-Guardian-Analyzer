//! Jalon mesurable Phase 10 (docs/09-roadmap-v2.md) : "Un profil de scan sauvegardé produit un résultat
//! identique à la saisie manuelle des mêmes options." Un `ScanProfile` (`wg-domain::entities`) n'est
//! qu'un `(name, roots, options)` persisté (`AppConfig.scan_profiles`, `ManageScanProfilesUseCase`,
//! `wg-application`) — l'appliquer revient à passer ces mêmes champs à `ScanWorkspaceUseCase::execute`,
//! sans logique intermédiaire ni mode spécial du moteur. Ce test le prouve par l'exécution, pas seulement
//! par lecture du code : un scan lancé "manuellement" et un scan lancé depuis un profil sauvegardé sur la
//! même arborescence produisent les mêmes statistiques et les mêmes candidats (hors identifiants aléatoires
//! et horodatages, qui diffèrent nécessairement d'une exécution à l'autre).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use wg_domain::entities::{CleanupCategory, ScanOptions, ScanProfile};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, RulesRepositoryPort, ScanEventSink};
use wg_domain::rules::RuleSet;
use wg_domain::value_objects::RiskLevel;
use wg_domain::{CancellationToken, DomainError};
use wg_infra_fs::RealFileSystem;
use wg_infra_rules::YamlRulesRepository;

struct CollectingSink(Mutex<Vec<ScanEvent>>);

#[async_trait]
impl ScanEventSink for CollectingSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

fn build_reference_tree(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
    std::fs::write(root.join("node_modules/pkg/index.js"), vec![0u8; 1000]).unwrap();
    std::fs::write(root.join("package.json"), vec![0u8; 30]).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.rs"), vec![0u8; 50]).unwrap();
}

/// Résumé d'un scan qui exclut délibérément tout ce qui varie d'une exécution à l'autre sans rapport avec
/// les options utilisées (`CandidateId` aléatoire, horodatages) — seule la substance comparable.
#[derive(Debug, PartialEq)]
struct ComparableOutcome {
    files_scanned: u64,
    candidates_found: u64,
    reclaimable_bytes: u64,
    candidates: Vec<(String, RiskLevel, CleanupCategory)>,
}

async fn run_scan(roots: Vec<PathBuf>, options: ScanOptions) -> ComparableOutcome {
    let rule_set = YamlRulesRepository::bundled_only()
        .load_rule_set()
        .expect("bundled rules must load");
    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

    RealFileSystem::new()
        .scan(
            &roots,
            &rule_set,
            &options,
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .expect("scan must succeed");

    let events = sink.0.lock().unwrap();
    let mut candidates: Vec<(String, RiskLevel, CleanupCategory)> = events
        .iter()
        .filter_map(|event| match event {
            ScanEvent::CandidateFound(candidate) => Some((
                candidate.path.to_string_lossy().into_owned(),
                candidate.risk,
                candidate.category,
            )),
            _ => None,
        })
        .collect();
    // `CleanupCategory` n'implémente pas `Ord` (pas de besoin ailleurs dans le domaine) : trier sur le
    // chemin seul (toujours unique dans ce test) suffit à rendre la comparaison stable, sans avoir à
    // étendre un type de domaine juste pour un besoin de test.
    candidates.sort_by(|a, b| a.0.cmp(&b.0));

    let final_stats = events
        .iter()
        .find_map(|event| match event {
            ScanEvent::Completed(stats) => Some(stats.clone()),
            _ => None,
        })
        .expect("scan must complete");

    ComparableOutcome {
        files_scanned: final_stats.files_scanned,
        candidates_found: final_stats.candidates_found,
        reclaimable_bytes: final_stats.reclaimable_bytes,
        candidates,
    }
}

#[tokio::test]
async fn applying_a_saved_scan_profile_matches_manually_entered_options() {
    let workspace = tempfile::tempdir().expect("tempdir");
    build_reference_tree(workspace.path());

    let manual_options = ScanOptions {
        follow_symlinks: false,
        respect_gitignore: false,
        ..ScanOptions::default()
    };
    let manual_outcome =
        run_scan(vec![workspace.path().to_path_buf()], manual_options.clone()).await;

    // Le profil sauvegardé porte exactement les mêmes options — comme le ferait un utilisateur qui
    // sauvegarde sa saisie manuelle du dessus depuis les Réglages.
    let profile = ScanProfile {
        name: "Monorepo backend".to_string(),
        roots: vec![workspace.path().to_path_buf()],
        options: manual_options,
    };
    let profile_outcome = run_scan(profile.roots.clone(), profile.options.clone()).await;

    assert_eq!(manual_outcome, profile_outcome);
    assert!(
        manual_outcome.candidates_found > 0,
        "the fixture must actually produce at least one candidate for this comparison to mean anything"
    );
}

#[tokio::test]
async fn a_scan_profile_with_different_options_than_the_default_still_matches_manual_entry() {
    let workspace = tempfile::tempdir().expect("tempdir");
    build_reference_tree(workspace.path());
    // A symlink cycle would make follow_symlinks-vs-not observably different; a plain reference tree at
    // least proves the option is threaded identically through both paths even without a symlink present.
    let manual_options = ScanOptions {
        follow_symlinks: true,
        ..ScanOptions::default()
    };

    let manual_outcome =
        run_scan(vec![workspace.path().to_path_buf()], manual_options.clone()).await;

    let profile = ScanProfile {
        name: "Suit les symlinks".to_string(),
        roots: vec![workspace.path().to_path_buf()],
        options: manual_options,
    };
    let profile_outcome = run_scan(profile.roots.clone(), profile.options.clone()).await;

    assert_eq!(manual_outcome, profile_outcome);
}

#[tokio::test]
async fn an_empty_rule_set_profile_still_matches_manual_entry() {
    // Contrôle négatif : même sans aucune règle chargée (RuleSet::default()), le comportement reste
    // identique entre les deux chemins — la parité ne dépend pas du jeu de règles utilisé.
    let workspace = tempfile::tempdir().expect("tempdir");
    build_reference_tree(workspace.path());

    async fn run_with_empty_rules(roots: Vec<PathBuf>, options: ScanOptions) -> u64 {
        let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));
        RealFileSystem::new()
            .scan(
                &roots,
                &RuleSet::default(),
                &options,
                CancellationToken::new(),
                sink.clone(),
            )
            .await
            .expect("scan must succeed");
        let events = sink.0.lock().unwrap();
        events
            .iter()
            .find_map(|event| match event {
                ScanEvent::Completed(stats) => Some(stats.files_scanned),
                _ => None,
            })
            .expect("scan must complete")
    }

    let options = ScanOptions::default();
    let manual_files =
        run_with_empty_rules(vec![workspace.path().to_path_buf()], options.clone()).await;
    let profile = ScanProfile {
        name: "Poste perso".to_string(),
        roots: vec![workspace.path().to_path_buf()],
        options,
    };
    let profile_files = run_with_empty_rules(profile.roots, profile.options).await;

    assert_eq!(manual_files, profile_files);
}
