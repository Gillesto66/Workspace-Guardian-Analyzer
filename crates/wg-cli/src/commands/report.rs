//! `wg report <path>` (docs/06-roadmap.md Phase 4) : exécute le pipeline complet Scan → Analyse →
//! Agrégation → Classification → Rapport, puis émet le rapport (JSON/CSV/HTML) sur la sortie standard ou
//! dans un fichier. `--output` écrit uniquement l'artefact de rapport demandé par l'utilisateur — jamais
//! une écriture dans le workspace scanné, qui reste gouvernée par `--dry-run` (docs/02-architecture.md §9).

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, ValueEnum};

use wg_application::use_cases::ReportFormat;
use wg_domain::entities::ScanOptions;
use wg_domain::ports::ReportBranding;
use wg_domain::CancellationToken;

use super::warn_omitted_candidates;
use crate::composition::build_container;

#[derive(Clone, Copy, ValueEnum)]
pub enum ReportFormatArg {
    Json,
    Csv,
    Html,
}

impl From<ReportFormatArg> for ReportFormat {
    fn from(format: ReportFormatArg) -> Self {
        match format {
            ReportFormatArg::Json => ReportFormat::Json,
            ReportFormatArg::Csv => ReportFormat::Csv,
            ReportFormatArg::Html => ReportFormat::Html,
        }
    }
}

#[derive(Args)]
pub struct ReportArgs {
    /// Répertoire racine à scanner.
    pub path: PathBuf,

    /// Format du rapport produit.
    #[arg(long, value_enum, default_value_t = ReportFormatArg::Json)]
    pub format: ReportFormatArg,

    /// Fichier de sortie. Sans cette option, le rapport est écrit sur la sortie standard.
    #[arg(long)]
    pub output: Option<PathBuf>,

    /// Mode simulation : le scan lit réellement le disque, mais aucune écriture/suppression ne serait
    /// jamais exécutée par ce même adaptateur (docs/02 §4.6).
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Suit les liens symboliques (défaut : non, docs/01-risques-cas-limites.md §1).
    #[arg(long, default_value_t = false)]
    pub follow_symlinks: bool,

    /// Active un plugin WASM Tier 2 par son identifiant (répétable, docs/adr/0009) — voir `wg scan
    /// --enable-plugin`.
    #[arg(long = "enable-plugin")]
    pub enable_plugin: Vec<String>,

    /// Fichier HTML injecté en en-tête du rapport (format `html` uniquement, docs/09-roadmap-v2.md
    /// Phase 10) — usage professionnel (rapport d'équipe/CI). Sans effet sur les formats json/csv.
    #[arg(long = "report-header")]
    pub report_header: Option<PathBuf>,

    /// Fichier HTML injecté en pied de page du rapport — voir `--report-header`.
    #[arg(long = "report-footer")]
    pub report_footer: Option<PathBuf>,
}

pub async fn run(args: ReportArgs) -> Result<()> {
    let container = build_container(args.dry_run, args.enable_plugin.clone());

    let options = ScanOptions {
        follow_symlinks: args.follow_symlinks,
        dry_run: args.dry_run,
        ..ScanOptions::default()
    };

    let outcome = container
        .scan_workspace
        .execute(vec![args.path.clone()], options, CancellationToken::new())
        .await?;

    warn_omitted_candidates(outcome.omitted_candidates);

    let branding = ReportBranding {
        header_html: read_optional_file(args.report_header.as_deref())?,
        footer_html: read_optional_file(args.report_footer.as_deref())?,
    };

    let report = container.generate_report.execute_with_branding(
        args.format.into(),
        &outcome.session,
        &outcome.top_candidates,
        &branding,
    )?;

    match args.output {
        Some(path) => std::fs::write(&path, &report)
            .with_context(|| format!("écriture du rapport dans {}", path.display()))?,
        None => println!("{report}"),
    }

    Ok(())
}

fn read_optional_file(path: Option<&std::path::Path>) -> Result<Option<String>> {
    match path {
        Some(path) => {
            let contents = std::fs::read_to_string(path)
                .with_context(|| format!("lecture de {}", path.display()))?;
            Ok(Some(contents))
        }
        None => Ok(None),
    }
}
