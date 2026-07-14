//! `wg report <path>` (docs/06-roadmap.md Phase 4) : exécute le pipeline complet Scan → Analyse →
//! Agrégation → Classification → Rapport, puis émet le rapport (JSON/CSV/HTML) sur la sortie standard ou
//! dans un fichier. `--output` écrit uniquement l'artefact de rapport demandé par l'utilisateur — jamais
//! une écriture dans le workspace scanné, qui reste gouvernée par `--dry-run` (docs/02-architecture.md §9).

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, ValueEnum};

use wg_application::use_cases::ReportFormat;
use wg_domain::entities::ScanOptions;
use wg_domain::CancellationToken;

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
}

pub async fn run(args: ReportArgs) -> Result<()> {
    let container = build_container(args.dry_run);

    let options = ScanOptions {
        follow_symlinks: args.follow_symlinks,
        dry_run: args.dry_run,
        ..ScanOptions::default()
    };

    let outcome = container
        .scan_workspace
        .execute(vec![args.path.clone()], options, CancellationToken::new())
        .await?;

    let report = container.generate_report.execute(
        args.format.into(),
        &outcome.session,
        &outcome.top_candidates,
    )?;

    match args.output {
        Some(path) => std::fs::write(&path, &report)
            .with_context(|| format!("écriture du rapport dans {}", path.display()))?,
        None => println!("{report}"),
    }

    Ok(())
}
