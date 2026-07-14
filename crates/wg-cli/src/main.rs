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
    }
}
