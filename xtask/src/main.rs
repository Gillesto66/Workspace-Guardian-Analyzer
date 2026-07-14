mod bench_scan;
mod check_fs_boundary;
mod generate_fixtures;
mod validate_rules_schema;

use anyhow::Result;
use clap::{Parser, Subcommand};

/// Allocateur global conditionnel (feature `dhat-heap`, docs/06-roadmap.md Phase 7) : choix fait à la
/// compilation, jamais au runtime — `bench-scan --dhat` sans ce build refuse explicitement de démarrer
/// plutôt que de mesurer silencieusement rien (voir `bench_scan::run`).
#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

#[derive(Parser)]
#[command(
    name = "xtask",
    about = "Outillage de développement Workspace Guardian"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Interdit std::fs/tokio::fs hors des crates d'infrastructure autorisées (docs/02 §4.6).
    CheckFsBoundary,
    /// Génère une arborescence synthétique (presets small/medium/large/xlarge).
    GenerateFixtures(generate_fixtures::Args),
    /// Valide les fichiers rules/**/*.yaml contre le schéma JSON.
    ValidateRulesSchema,
    /// Exécute le scan sur un preset et compare au baseline de performance.
    BenchScan(bench_scan::Args),
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::CheckFsBoundary => check_fs_boundary::run(),
        Commands::GenerateFixtures(args) => generate_fixtures::run(args),
        Commands::ValidateRulesSchema => validate_rules_schema::run(),
        Commands::BenchScan(args) => bench_scan::run(args),
    }
}
