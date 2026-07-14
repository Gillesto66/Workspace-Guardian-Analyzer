//! Jalon Phase 4 (docs/06-roadmap.md) : "Un cycle complet dry-run (scan → rapport) ne produit aucun appel
//! syscall d'écriture/suppression [...] TrashPort/écriture bloqués en erreur volontaire pour prouver
//! qu'ils ne sont jamais appelés en dry-run."
//!
//! Preuve à deux niveaux :
//! - Niveau type : `ScanWorkspaceUseCase::execute` et `GenerateReportUseCase::execute` n'acceptent même
//!   pas de `TrashPort` en paramètre — le pipeline complet scan → rapport ne peut, par construction,
//!   invoquer aucune écriture/suppression (`wg-infra-trash`, la corbeille système réelle, n'existe pas
//!   avant la Phase 6). Ce n'est donc pas seulement vérifié à l'exécution : c'est impossible à exprimer.
//! - Niveau exécution : le seul `TrashPort` atteignable aujourd'hui en dry-run,
//!   `DryRunFileSystemDecorator` (ADR 0005), double aussi comme `FileSystemPort` pour ce même cycle. On
//!   exécute le pipeline réel sur un vrai répertoire, puis on sollicite explicitement ce même adaptateur
//!   en tant que `TrashPort` sur les mêmes fichiers : la preuve la plus directe qu'aucune écriture réelle
//!   n'a lieu est qu'ils existent toujours, intacts, ensuite.

use std::path::Path;
use std::sync::Arc;

use wg_application::use_cases::{GenerateReportUseCase, ReportFormat, ScanWorkspaceUseCase};
use wg_domain::entities::ScanOptions;
use wg_domain::ports::{FileSystemPort, ReportGeneratorPort, RulesRepositoryPort, TrashPort};
use wg_domain::CancellationToken;
use wg_infra_fs::{DryRunFileSystemDecorator, RealFileSystem};
use wg_infra_report::ReportGenerator;
use wg_infra_rules::YamlRulesRepository;

fn write_nodejs_fixture(root: &Path) {
    std::fs::create_dir_all(root.join("node_modules/some-package")).expect("mkdir");
    std::fs::write(root.join("package.json"), b"{\"name\":\"demo\"}").expect("write package.json");
    std::fs::write(
        root.join("node_modules/some-package/index.js"),
        b"module.exports = {};",
    )
    .expect("write index.js");
}

#[tokio::test]
async fn a_full_dry_run_pipeline_from_scan_to_report_never_writes_to_disk() {
    let temp = tempfile::tempdir().expect("tempdir");
    write_nodejs_fixture(temp.path());

    let real_file_system: Arc<dyn FileSystemPort> = Arc::new(RealFileSystem::new());
    let dry_run_decorator = Arc::new(DryRunFileSystemDecorator::new(real_file_system));
    let file_system: Arc<dyn FileSystemPort> = dry_run_decorator.clone();
    let rules_repository: Arc<dyn RulesRepositoryPort> =
        Arc::new(YamlRulesRepository::bundled_only());
    let report_generator: Arc<dyn ReportGeneratorPort> = Arc::new(ReportGenerator::new());

    let scan_use_case = ScanWorkspaceUseCase::new(file_system, rules_repository);
    let report_use_case = GenerateReportUseCase::new(report_generator);

    let options = ScanOptions {
        dry_run: true,
        ..ScanOptions::default()
    };

    let outcome = scan_use_case
        .execute(
            vec![temp.path().to_path_buf()],
            options,
            CancellationToken::new(),
        )
        .await
        .expect("dry-run scan must succeed");

    assert_eq!(outcome.session.stats.candidates_found, 1);
    assert!(outcome.top_candidates[0].path.ends_with("node_modules"));

    for format in [ReportFormat::Json, ReportFormat::Csv, ReportFormat::Html] {
        let report = report_use_case
            .execute(format, &outcome.session, &outcome.top_candidates)
            .expect("report generation must succeed");
        assert!(
            report.contains("node_modules"),
            "the {format:?} report must reflect the real candidate found on disk"
        );
    }

    // Le pipeline ci-dessus ne référence aucun `TrashPort` : impossible d'écrire/supprimer, par
    // construction. On sollicite maintenant explicitement le seul `TrashPort` atteignable en dry-run,
    // sur les mêmes fichiers, pour prouver qu'il ne touche jamais le disque réel non plus.
    let target = temp.path().join("node_modules");
    dry_run_decorator
        .move_to_trash(std::slice::from_ref(&target))
        .await
        .expect("simulated dry-run move must succeed");
    dry_run_decorator
        .delete_permanently(std::slice::from_ref(&target))
        .await
        .expect("simulated dry-run delete must succeed");

    assert!(
        target.exists(),
        "node_modules must still exist after the full dry-run cycle"
    );
    assert!(
        target.join("some-package/index.js").exists(),
        "files inside node_modules must be untouched after the full dry-run cycle"
    );
}
