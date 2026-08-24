//! Jalon Phase 2 (docs/06-roadmap.md) : "100 % des fixtures d'écosystème produisent exactement les
//! candidats attendus (test de non-régression golden-file par écosystème)." Une fonction de test par
//! écosystème (docs/07-tests-acceptation.md §3 : `scan_<ecosystem>_project`), contre les 11 fixtures
//! minimales de `tests/fixtures/ecosystems/` et le jeu de règles **bundled réel** (pas un double de
//! test) — preuve que les fichiers `rules/ecosystems/*.yaml` livrés produisent la classification
//! attendue, pas seulement que le moteur de matching fonctionne en isolation.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use wg_domain::entities::{CandidateOrigin, ScanOptions};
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

struct ExpectedTarget {
    rule_target_id: &'static str,
    risk: RiskLevel,
}

async fn assert_ecosystem_fixture(
    ecosystem_id: &str,
    fixture_dir_name: &str,
    expected: &[ExpectedTarget],
) {
    let fixture_root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/ecosystems"))
        .join(fixture_dir_name);
    assert!(
        fixture_root.exists(),
        "fixture directory must exist: {}",
        fixture_root.display()
    );

    let rule_set = YamlRulesRepository::bundled_only()
        .load_rule_set()
        .expect("bundled rules must load");

    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));
    RealFileSystem::new()
        .scan(
            &[fixture_root],
            &rule_set,
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .expect("scan must succeed");

    let events = sink.0.lock().unwrap();

    let detected = events
        .iter()
        .any(|event| matches!(event, ScanEvent::EcosystemDetected { ecosystem_id: id, .. } if id == ecosystem_id));
    assert!(
        detected,
        "{ecosystem_id}: EcosystemDetected event must be emitted for its own trigger file"
    );

    let mut found: Vec<(String, RiskLevel)> = events
        .iter()
        .filter_map(|event| match event {
            ScanEvent::CandidateFound(candidate) => match &candidate.origin {
                CandidateOrigin::EcosystemRule {
                    ecosystem_id: id,
                    rule_target_id,
                    ..
                } if id == ecosystem_id => Some((rule_target_id.clone(), candidate.risk)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    found.sort();

    let mut wanted: Vec<(String, RiskLevel)> = expected
        .iter()
        .map(|target| (target.rule_target_id.to_string(), target.risk))
        .collect();
    wanted.sort();

    assert_eq!(
        found, wanted,
        "{ecosystem_id}: candidates do not exactly match the golden expectation"
    );
}

#[tokio::test]
async fn scan_nodejs_project() {
    assert_ecosystem_fixture(
        "nodejs",
        "nodejs",
        &[
            ExpectedTarget {
                rule_target_id: "node_modules",
                risk: RiskLevel::Safe,
            },
            ExpectedTarget {
                rule_target_id: "dist",
                risk: RiskLevel::ReviewRecommended,
            },
        ],
    )
    .await;
}

#[tokio::test]
async fn scan_rust_project() {
    assert_ecosystem_fixture(
        "rust",
        "rust",
        &[ExpectedTarget {
            rule_target_id: "target",
            risk: RiskLevel::Safe,
        }],
    )
    .await;
}

#[tokio::test]
async fn scan_python_project() {
    assert_ecosystem_fixture(
        "python",
        "python",
        &[
            ExpectedTarget {
                rule_target_id: "pycache",
                risk: RiskLevel::Safe,
            },
            ExpectedTarget {
                rule_target_id: "venv",
                risk: RiskLevel::Safe,
            },
        ],
    )
    .await;
}

#[tokio::test]
async fn scan_php_project() {
    assert_ecosystem_fixture(
        "php",
        "php",
        &[ExpectedTarget {
            rule_target_id: "vendor",
            risk: RiskLevel::Safe,
        }],
    )
    .await;
}

#[tokio::test]
async fn scan_dart_flutter_project() {
    assert_ecosystem_fixture(
        "dart_flutter",
        "dart_flutter",
        &[
            ExpectedTarget {
                rule_target_id: "build",
                risk: RiskLevel::Safe,
            },
            ExpectedTarget {
                rule_target_id: "dart_tool",
                risk: RiskLevel::Safe,
            },
        ],
    )
    .await;
}

#[tokio::test]
async fn scan_go_project() {
    assert_ecosystem_fixture(
        "go",
        "go",
        &[
            ExpectedTarget {
                rule_target_id: "bin",
                risk: RiskLevel::ReviewRecommended,
            },
            ExpectedTarget {
                rule_target_id: "vendor",
                risk: RiskLevel::ReviewRecommended,
            },
        ],
    )
    .await;
}

#[tokio::test]
async fn scan_java_maven_project() {
    assert_ecosystem_fixture(
        "java_maven",
        "java_maven",
        &[ExpectedTarget {
            rule_target_id: "target",
            risk: RiskLevel::Safe,
        }],
    )
    .await;
}

#[tokio::test]
async fn scan_java_gradle_project() {
    // La cible "dot_gradle" (rules/ecosystems/java_gradle.yaml) n'a volontairement pas de fixture
    // dédiée : un dossier `.gradle/` réaliste (cache Gradle) est coûteux à maintenir dans le dépôt
    // pour un gain de couverture nul, la résolution d'une cible en chemin existant (y compris à nom
    // pointé) étant déjà exercée par les tests unitaires de `wg_domain::services::rules_engine`.
    // Seule la cible "build" est donc vérifiée ici.
    assert_ecosystem_fixture(
        "java_gradle",
        "java_gradle",
        &[ExpectedTarget {
            rule_target_id: "build",
            risk: RiskLevel::Safe,
        }],
    )
    .await;
}

#[tokio::test]
async fn scan_dotnet_project() {
    assert_ecosystem_fixture(
        "dotnet",
        "dotnet",
        &[
            ExpectedTarget {
                rule_target_id: "bin",
                risk: RiskLevel::Safe,
            },
            ExpectedTarget {
                rule_target_id: "obj",
                risk: RiskLevel::Safe,
            },
        ],
    )
    .await;
}

#[tokio::test]
async fn scan_ruby_project() {
    assert_ecosystem_fixture(
        "ruby",
        "ruby",
        &[
            ExpectedTarget {
                rule_target_id: "vendor_bundle",
                risk: RiskLevel::Safe,
            },
            ExpectedTarget {
                rule_target_id: "dot_bundle",
                risk: RiskLevel::Safe,
            },
        ],
    )
    .await;
}

#[tokio::test]
async fn scan_cpp_cmake_project() {
    assert_ecosystem_fixture(
        "cpp_cmake",
        "cpp_cmake",
        &[
            ExpectedTarget {
                rule_target_id: "build",
                risk: RiskLevel::Safe,
            },
            ExpectedTarget {
                rule_target_id: "compile_commands",
                risk: RiskLevel::Safe,
            },
        ],
    )
    .await;
}

#[tokio::test]
async fn all_11_ecosystems_have_a_dedicated_fixture_directory() {
    let ecosystems_dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../rules/ecosystems"));
    let bundled_count = std::fs::read_dir(&ecosystems_dir)
        .expect("rules/ecosystems must exist")
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .path()
                .extension()
                .and_then(|ext| ext.to_str())
                == Some("yaml")
        })
        .count();

    let fixtures_dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/ecosystems"));
    let fixture_count = std::fs::read_dir(&fixtures_dir)
        .expect("fixtures/ecosystems must exist")
        .filter(|e| e.is_ok())
        .count();

    assert_eq!(
        bundled_count, 11,
        "expected exactly 11 bundled ecosystem rule files"
    );
    assert_eq!(
        fixture_count, 11,
        "expected exactly 11 golden fixture directories, one per ecosystem"
    );
}
