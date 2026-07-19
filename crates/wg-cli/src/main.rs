mod commands;
mod composition;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "wg",
    about = "Workspace Guardian — moteur headless (scan, rapports, suppression sécurisée)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scanne un répertoire et affiche les statistiques + candidats bruts en JSON.
    Scan(commands::scan::ScanArgs),
    /// Scanne un répertoire et produit un rapport (JSON/CSV/HTML).
    Report(commands::report::ReportArgs),
    /// Scanne un répertoire et supprime les candidats éligibles (corbeille système).
    Clean(commands::clean::CleanArgs),
    /// Audite l'espace récupérable d'un répertoire pour un pipeline CI (docs/09-roadmap-v2.md Phase 12) —
    /// jamais de suppression, code de sortie non-zéro si `--threshold-bytes` est dépassé.
    Audit(commands::audit::AuditArgs),
    /// Exporte/importe le profil utilisateur (favoris, exclusions, profils de scan, règles utilisateur)
    /// d'une machine à l'autre (docs/09-roadmap-v2.md Phase 13).
    Profile(commands::profile::ProfileArgs),
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    match cli.command {
        Commands::Scan(args) => commands::scan::run(args).await,
        Commands::Report(args) => commands::report::run(args).await,
        Commands::Clean(args) => commands::clean::run(args).await,
        Commands::Audit(args) => {
            let exit_code = commands::audit::run(args).await?;
            std::process::exit(exit_code);
        }
        Commands::Profile(args) => commands::profile::run(args).await,
    }
}
