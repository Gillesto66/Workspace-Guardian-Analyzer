//! Jalon Phase 4 (docs/06-roadmap.md) : "Les 3 formats d'export sont validés par comparaison à des
//! fichiers de référence (golden files) sur un jeu de candidats fixe." Le jeu de candidats et la session
//! sont entièrement déterministes (UUID/dates fixes) pour que la comparaison soit stable d'un run à
//! l'autre.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use chrono::{TimeZone, Utc};
use uuid::Uuid;

use wg_domain::entities::{
    CandidateKind, CandidateOrigin, CleanupCandidate, CleanupCategory, ScanOptions, ScanSession,
    ScanStats, ScanStatus,
};
use wg_domain::ports::{ReportBranding, ReportGeneratorPort};
use wg_domain::value_objects::{CandidateId, Confidence, FileSize, RiskLevel, ScanSessionId};
use wg_infra_report::ReportGenerator;

fn fixed_time(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
}

fn fixture_session_and_candidates() -> (ScanSession, Vec<CleanupCandidate>) {
    let session = ScanSession {
        id: ScanSessionId(Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap()),
        roots: vec![PathBuf::from("/workspace/demo")],
        started_at: Utc.with_ymd_and_hms(2024, 1, 1, 8, 0, 0).unwrap(),
        finished_at: Some(Utc.with_ymd_and_hms(2024, 1, 1, 8, 0, 5).unwrap()),
        status: ScanStatus::Completed,
        stats: ScanStats {
            files_scanned: 1200,
            directories_scanned: 340,
            bytes_scanned: 512_000_000,
            candidates_found: 2,
            reclaimable_bytes: 210_000_000,
            errors: 0,
            permission_denied: 0,
            symlinks_skipped: 0,
            network_paths_detected: 0,
            duration: Duration::from_secs(5),
        },
        checkpoints: vec![],
        options: ScanOptions::default(),
    };

    let candidates = vec![
        CleanupCandidate {
            id: CandidateId(Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap()),
            path: PathBuf::from("/workspace/demo/node_modules"),
            kind: CandidateKind::Directory,
            size: FileSize::bytes(200_000_000),
            origin: CandidateOrigin::EcosystemRule {
                ecosystem_id: "nodejs".to_string(),
                trigger_file: PathBuf::from("/workspace/demo/package.json"),
                rule_target_id: "node_modules".to_string(),
            },
            risk: RiskLevel::Safe,
            confidence: Confidence::new(1.0),
            category: CleanupCategory::Dependencies,
            last_modified: fixed_time(1_700_000_000),
            description: "Dépendances installées, régénérables via npm/yarn/pnpm install"
                .to_string(),
            is_excluded_permanently: false,
            is_favorite: false,
        },
        CleanupCandidate {
            id: CandidateId(Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap()),
            path: PathBuf::from("/workspace/demo/backup, old.zip"),
            kind: CandidateKind::File,
            size: FileSize::bytes(10_000_000),
            origin: CandidateOrigin::Heuristic {
                detector_id: "archive".to_string(),
                matched_signal: "extension:.zip".to_string(),
            },
            risk: RiskLevel::ReviewRecommended,
            confidence: Confidence::new(0.6),
            category: CleanupCategory::Archive,
            last_modified: fixed_time(1_690_000_000),
            description: "Archive détectée par extension — vérifier avant suppression".to_string(),
            is_excluded_permanently: false,
            is_favorite: false,
        },
    ];

    (session, candidates)
}

#[test]
fn json_export_matches_golden_file() {
    let (session, candidates) = fixture_session_and_candidates();
    let generator = ReportGenerator::new();
    let json = generator
        .generate_json(&session, &candidates)
        .expect("json generation must succeed");

    let golden = include_str!("golden/report.json");
    assert_eq!(json.trim(), golden.trim());
}

#[test]
fn csv_export_matches_golden_file() {
    let (_session, candidates) = fixture_session_and_candidates();
    let generator = ReportGenerator::new();
    let csv = generator
        .generate_csv(&candidates)
        .expect("csv generation must succeed");

    let golden = include_str!("golden/report.csv");
    assert_eq!(
        csv.replace("\r\n", "\n").trim(),
        golden.replace("\r\n", "\n").trim()
    );
}

#[test]
fn html_export_matches_golden_file() {
    let (session, candidates) = fixture_session_and_candidates();
    let generator = ReportGenerator::new();
    let html = generator
        .generate_html(&session, &candidates)
        .expect("html generation must succeed");

    let golden = include_str!("golden/report.html");
    assert_eq!(
        html.replace("\r\n", "\n").trim(),
        golden.replace("\r\n", "\n").trim()
    );
}

#[test]
fn html_export_with_branding_injects_header_and_footer_around_the_unchanged_report_body() {
    let (session, candidates) = fixture_session_and_candidates();
    let generator = ReportGenerator::new();
    let branding = ReportBranding {
        header_html: Some("<p>Rapport interne — Équipe Plateforme</p>".to_string()),
        footer_html: Some("<p>Confidentiel — ne pas diffuser</p>".to_string()),
    };

    let html = generator
        .generate_html_with_branding(&session, &candidates, &branding)
        .expect("html generation with branding must succeed");

    assert!(html.contains(
        r#"<div class="custom-header"><p>Rapport interne — Équipe Plateforme</p></div>"#
    ));
    assert!(
        html.contains(r#"<div class="custom-footer"><p>Confidentiel — ne pas diffuser</p></div>"#)
    );

    // Le reste du rapport (hors en-tête/pied de page) reste identique au cas par défaut : la
    // personnalisation n'altère jamais le contenu des candidats eux-mêmes.
    let default_html = generator
        .generate_html(&session, &candidates)
        .expect("default html generation must succeed");
    let body_without_header_footer = html
        .replace(
            r#"<div class="custom-header"><p>Rapport interne — Équipe Plateforme</p></div>
"#,
            "",
        )
        .replace(
            r#"<div class="custom-footer"><p>Confidentiel — ne pas diffuser</p></div>
"#,
            "",
        );
    assert_eq!(
        body_without_header_footer.replace("\r\n", "\n").trim(),
        default_html.replace("\r\n", "\n").trim()
    );
}

#[test]
fn html_export_without_branding_never_renders_custom_header_or_footer_markup() {
    let (session, candidates) = fixture_session_and_candidates();
    let generator = ReportGenerator::new();

    let html = generator
        .generate_html_with_branding(&session, &candidates, &ReportBranding::default())
        .expect("html generation must succeed");

    assert!(!html.contains("custom-header\">"));
    assert!(!html.contains("custom-footer\">"));
}

#[test]
fn csv_export_correctly_escapes_a_path_containing_a_comma() {
    let (_session, candidates) = fixture_session_and_candidates();
    let generator = ReportGenerator::new();
    let csv = generator
        .generate_csv(&candidates)
        .expect("csv generation must succeed");

    assert!(csv.contains("\"/workspace/demo/backup, old.zip\""));
}
