//! Jalon Phase 11 (docs/09-roadmap-v2.md, docs/adr/0010) : "Deux fichiers identiques par contenu mais de
//! noms différents sont signalés comme doublons, avec le niveau de risque HighRisk (anciennement Manual,
//! voir docs/adr/0014-risk-level-four-tiers.md)." Contrairement aux tests
//! unitaires de `wg-infra-fs`/`wg-testkit` (qui construisent un `RuleSet` directement en code), ce test
//! passe par le chemin de configuration réel — un `heuristics.yaml` utilisateur, chargé par
//! `YamlRulesRepository` — pour prouver que la détection est bien activable sans recompilation, comme pour
//! tout autre seuil heuristique (`heuristic_threshold_configuration.rs`).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use wg_domain::entities::{CandidateOrigin, CleanupCategory, ScanOptions};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, RulesRepositoryPort, ScanEventSink};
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

#[tokio::test]
async fn duplicate_detection_enabled_via_user_config_flags_identical_files_as_high_risk() {
    let workspace = tempfile::tempdir().expect("workspace tempdir");
    let content = vec![b'x'; 4096];
    std::fs::write(workspace.path().join("invoice_2026.pdf"), &content).unwrap();
    std::fs::write(workspace.path().join("invoice_2026_backup.pdf"), &content).unwrap();
    std::fs::write(workspace.path().join("unrelated.pdf"), vec![b'y'; 4096]).unwrap();

    // Désactivée par défaut (bundled) : aucun doublon signalé tant que l'utilisateur ne l'active pas.
    let bundled_only = YamlRulesRepository::bundled_only();
    let rule_set = bundled_only.load_rule_set().expect("rule set must load");
    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));
    RealFileSystem::new()
        .scan(
            &[workspace.path().to_path_buf()],
            &rule_set,
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .expect("scan must succeed");
    let any_duplicate_by_default = sink.0.lock().unwrap().iter().any(|event| {
        matches!(
            event,
            ScanEvent::CandidateFound(candidate)
                if matches!(candidate.origin, CandidateOrigin::DuplicateContent { .. })
        )
    });
    assert!(
        !any_duplicate_by_default,
        "duplicate detection must stay inert without explicit user opt-in"
    );

    // Seuil abaissé à 1 Ko (les fichiers de test sont minuscules) et détection activée explicitement, via
    // le même mécanisme de surcouche utilisateur que tout autre seuil heuristique — aucun code Rust
    // n'est touché entre les deux scans de ce test.
    let user_rules_dir = tempfile::tempdir().expect("user rules tempdir");
    std::fs::write(
        user_rules_dir.path().join("heuristics.yaml"),
        "duplicate_detection:\n  enabled: true\n  min_size_mb: 0\n",
    )
    .unwrap();
    // `min_size_mb: 0` correspond à un seuil de 0 octet — tout fichier éligible est hashé, y compris les
    // petits fichiers de ce test.
    let with_override = YamlRulesRepository::new(Some(user_rules_dir.path().to_path_buf()));
    let rule_set = with_override
        .load_rule_set()
        .expect("rule set with override must load");

    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));
    RealFileSystem::new()
        .scan(
            &[workspace.path().to_path_buf()],
            &rule_set,
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .expect("scan must succeed");

    let events = sink.0.lock().unwrap();
    let duplicate_candidates: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            ScanEvent::CandidateFound(candidate)
                if matches!(candidate.origin, CandidateOrigin::DuplicateContent { .. }) =>
            {
                Some(candidate.clone())
            }
            _ => None,
        })
        .collect();

    assert_eq!(
        duplicate_candidates.len(),
        1,
        "exactly one of the two identical files must be flagged, the unrelated third file never"
    );
    let duplicate = &duplicate_candidates[0];
    assert_eq!(
        duplicate.risk,
        RiskLevel::HighRisk,
        "a content duplicate must never be Safe — one of the two copies may be intentional"
    );
    assert_eq!(duplicate.category, CleanupCategory::DuplicateFile);
    assert_eq!(
        duplicate.path,
        workspace.path().join("invoice_2026_backup.pdf"),
        "the alphabetically later path is flagged, the earlier one is kept"
    );
}
