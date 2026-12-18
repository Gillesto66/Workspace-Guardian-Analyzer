mod commands;
mod composition;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "wg",
    version,
    about = "Workspace Guardian — analyse de workspaces et boîte à outils PC (santé, espace, réglages, réparation)"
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

    /// Liste les packs d'actions de la boîte à outils PC et la commande de chacun.
    #[command(visible_alias = "aide-pc")]
    Packs,
    /// Vérifier l'état de mon PC : score de santé, contrôles, recommandations, présentation animée.
    #[command(visible_alias = "verifier")]
    Health(commands::toolkit::health::HealthArgs),
    /// Peser un répertoire et classer ses sous-dossiers par poids.
    #[command(visible_alias = "poids")]
    Size(commands::toolkit::size::SizeArgs),
    /// Libérer de l'espace : fichiers temporaires, caches Windows, corbeille, caches de développement.
    #[command(visible_alias = "liberer")]
    Free(commands::toolkit::free::FreeArgs),
    /// Libérer de la RAM : mettre en veille, geler ou fermer des applications, mode intelligent.
    #[command(visible_alias = "memoire")]
    Ram(commands::toolkit::ram::RamArgs),
    /// Réglages réversibles : accélérer, vie privée, personnaliser.
    #[command(visible_alias = "reglages")]
    Tweak(commands::toolkit::tweak::TweakArgs),
    /// Maintenance : réparer Windows, réseau, alimentation, point de restauration.
    #[command(visible_alias = "reparer")]
    Maintenance(commands::toolkit::maintenance::MaintenanceArgs),
    /// Programmes lancés au démarrage.
    #[command(visible_alias = "demarrage")]
    Startup(commands::toolkit::inventory::StartupArgs),
    /// Applications installées et désinstallation.
    #[command(visible_alias = "applis")]
    Apps(commands::toolkit::inventory::AppsArgs),
    /// Services Windows optionnels.
    Services(commands::toolkit::inventory::ServicesArgs),
    /// Journal des actions de la boîte à outils.
    Journal(commands::toolkit::inventory::JournalArgs),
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
        Commands::Packs => {
            commands::toolkit::run_packs();
            Ok(())
        }
        Commands::Health(args) => commands::toolkit::health::run(args).await,
        Commands::Size(args) => commands::toolkit::size::run(args).await,
        Commands::Free(args) => commands::toolkit::free::run(args).await,
        Commands::Ram(args) => commands::toolkit::ram::run(args).await,
        Commands::Tweak(args) => commands::toolkit::tweak::run(args).await,
        Commands::Maintenance(args) => commands::toolkit::maintenance::run(args).await,
        Commands::Startup(args) => commands::toolkit::inventory::run_startup(args).await,
        Commands::Apps(args) => commands::toolkit::inventory::run_apps(args).await,
        Commands::Services(args) => commands::toolkit::inventory::run_services(args).await,
        Commands::Journal(args) => commands::toolkit::inventory::run_journal(args).await,
    }
}
