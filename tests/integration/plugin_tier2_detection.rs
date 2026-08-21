//! Jalon mesurable Phase 9 (docs/09-roadmap-v2.md) : "Un plugin WASM de démonstration détecte un cas que
//! le Tier 1 (YAML) ne peut pas exprimer, testé en intégration au même titre que les 11 écosystèmes
//! bundled" (voir `ecosystem_fixtures_golden.rs` pour le pendant Tier 1). Le plugin de démonstration
//! (`examples/wg-plugin-demo-monorepo`) détecte la co-présence de `package.json` et `Cargo.toml` dans un
//! même dossier — une condition sur deux triggers indépendants qu'aucune règle YAML Tier 1 ne peut
//! exprimer, `rule_merge` ne faisant que fusionner des règles indépendantes par id, jamais les combiner
//! par une logique "ET" (docs/adr/0009).
//!
//! Compile le plugin de démonstration à la volée (`cargo build --target wasm32-unknown-unknown`) plutôt
//! que de committer un binaire `.wasm` — cohérent avec le principe du dépôt de ne jamais versionner
//! d'artefact de build. Nécessite la cible installée (`rustup target add wasm32-unknown-unknown`,
//! `docs/guides/authoring-wasm-plugins.md` §5) ; échoue avec un message explicite sinon, jamais un
//! panic sans contexte.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use wg_domain::entities::{CandidateOrigin, ScanOptions};
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, PluginDetectorPort, ScanEventSink};
use wg_domain::rules::RuleSet;
use wg_domain::value_objects::RiskLevel;
use wg_domain::{CancellationToken, DomainError};
use wg_infra_fs::RealFileSystem;
use wg_plugin_wasm::WasmPluginDetector;

struct CollectingSink(Mutex<Vec<ScanEvent>>);

#[async_trait]
impl ScanEventSink for CollectingSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

fn demo_plugin_crate_dir() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../examples/wg-plugin-demo-monorepo"
    ))
}

/// Compile le plugin de démonstration pour `wasm32-unknown-unknown` et retourne le chemin du `.wasm`
/// produit. Le crate est une racine de workspace indépendante (`[workspace]` vide dans son
/// `Cargo.toml`) : la compilation produit son propre répertoire `target/`, sans contention avec celui de
/// cette suite de tests.
fn build_demo_plugin_wasm() -> PathBuf {
    let crate_dir = demo_plugin_crate_dir();
    let manifest_path = crate_dir.join("Cargo.toml");

    let status = Command::new("cargo")
        .args([
            "build",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(&manifest_path)
        .status()
        .expect("cargo must be on PATH to build the demo plugin");

    assert!(
        status.success(),
        "failed to build the demo plugin — is the `wasm32-unknown-unknown` target installed? \
         (`rustup target add wasm32-unknown-unknown`, docs/guides/authoring-wasm-plugins.md §5)"
    );

    crate_dir
        .join("target/wasm32-unknown-unknown/release/wg_plugin_demo_monorepo.wasm")
        .canonicalize()
        .expect("the built .wasm artifact must exist at the expected path")
}

fn install_demo_plugin_into(plugins_dir: &Path) {
    std::fs::create_dir_all(plugins_dir).expect("create plugins dir");
    let wasm_path = build_demo_plugin_wasm();
    std::fs::copy(&wasm_path, plugins_dir.join("demo.wasm")).expect("copy compiled plugin");
    std::fs::copy(
        demo_plugin_crate_dir().join("manifest.json"),
        plugins_dir.join("demo.json"),
    )
    .expect("copy plugin manifest");
}

#[tokio::test]
async fn a_demo_plugin_detects_a_cross_ecosystem_condition_the_tier1_rules_cannot_express() {
    let plugins_dir = tempfile::tempdir().expect("tempdir for plugins");
    install_demo_plugin_into(plugins_dir.path());

    let detector = WasmPluginDetector::load_from_dir(
        plugins_dir.path(),
        vec!["monorepo_node_rust".to_string()],
    )
    .expect("loading the demo plugin must succeed");
    assert_eq!(
        detector
            .list_plugins()
            .expect("list_plugins must succeed")
            .len(),
        1,
        "the demo plugin must be discovered"
    );

    let workspace = tempfile::tempdir().expect("tempdir for the scanned fixture");
    std::fs::write(workspace.path().join("package.json"), "{}").expect("write package.json");
    std::fs::write(workspace.path().join("Cargo.toml"), "[package]\n").expect("write Cargo.toml");
    // The target a matched rule resolves to must actually exist on disk to be emitted as a candidate
    // (`emit_rule_target_matched`, shared between Tier 1 and Tier 2, docs/02-architecture.md §4.2) — same
    // requirement as any ecosystem rule target (e.g. `node_modules` must exist, not just `package.json`).
    std::fs::create_dir_all(workspace.path().join(".monorepo-cache"))
        .expect("create the hypothetical combined-cache target");

    let file_system = RealFileSystem::new().with_plugin_detector(Arc::new(detector));
    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

    // `RuleSet::default()` : Tier 1 désactivé — le seul candidat possible provient du plugin Tier 2,
    // preuve non ambiguë que la détection ne vient pas d'une règle YAML.
    file_system
        .scan(
            &[workspace.path().to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .expect("scan must succeed");

    let events = sink.0.lock().unwrap();

    let plugin_candidate = events.iter().find_map(|event| match event {
        ScanEvent::CandidateFound(candidate) => match &candidate.origin {
            CandidateOrigin::PluginRule {
                plugin_id,
                ecosystem_id,
                rule_target_id,
                ..
            } => Some((
                plugin_id.clone(),
                ecosystem_id.clone(),
                rule_target_id.clone(),
                candidate.risk,
            )),
            _ => None,
        },
        _ => None,
    });

    let (plugin_id, ecosystem_id, rule_target_id, risk) =
        plugin_candidate.expect("a PluginRule-origin candidate must be produced");
    assert_eq!(plugin_id, "monorepo_node_rust");
    assert_eq!(ecosystem_id, "monorepo_node_rust");
    assert_eq!(rule_target_id, "monorepo_combined_cache");
    assert_eq!(
        risk,
        RiskLevel::Advanced,
        "a Tier 2 detection must never default to Safe"
    );
}

#[tokio::test]
async fn the_demo_plugin_stays_inert_without_both_triggers_present() {
    let plugins_dir = tempfile::tempdir().expect("tempdir for plugins");
    install_demo_plugin_into(plugins_dir.path());

    let detector = WasmPluginDetector::load_from_dir(
        plugins_dir.path(),
        vec!["monorepo_node_rust".to_string()],
    )
    .expect("loading the demo plugin must succeed");

    let workspace = tempfile::tempdir().expect("tempdir for the scanned fixture");
    // Only the Node.js trigger — the Rust one is deliberately absent.
    std::fs::write(workspace.path().join("package.json"), "{}").expect("write package.json");

    let file_system = RealFileSystem::new().with_plugin_detector(Arc::new(detector));
    let sink = Arc::new(CollectingSink(Mutex::new(Vec::new())));

    file_system
        .scan(
            &[workspace.path().to_path_buf()],
            &RuleSet::default(),
            &ScanOptions::default(),
            CancellationToken::new(),
            sink.clone(),
        )
        .await
        .expect("scan must succeed");

    let events = sink.0.lock().unwrap();
    let has_plugin_candidate = events.iter().any(|event| {
        matches!(
            event,
            ScanEvent::CandidateFound(candidate)
                if matches!(candidate.origin, CandidateOrigin::PluginRule { .. })
        )
    });

    assert!(
        !has_plugin_candidate,
        "the demo plugin must stay silent when only one of the two triggers is present"
    );
}
