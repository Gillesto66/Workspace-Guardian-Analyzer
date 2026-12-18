//! `wg startup` (alias `wg demarrage`), `wg apps` (alias `wg applis`), `wg services`, `wg journal` :
//! inventaires du poste et leurs actions unitaires.

use anyhow::{anyhow, Result};
use clap::{Args, Subcommand};
use wg_domain::toolkit::actions::{AppKind, ServiceStartMode, ServiceStatus, StartupScope};

use super::output::{confirm, human, on_off, print_json, section};
use crate::composition::build_toolkit;

#[derive(Args)]
pub struct StartupArgs {
    #[command(subcommand)]
    pub command: StartupCommand,
}

#[derive(Subcommand)]
pub enum StartupCommand {
    /// Liste les programmes lancés à l'ouverture de session.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Réactive un programme au démarrage.
    Enable { id: String },
    /// Désactive un programme au démarrage (réversible, rien n'est supprimé).
    Disable { id: String },
}

fn scope_label(scope: StartupScope) -> &'static str {
    match scope {
        StartupScope::CurrentUser => "utilisateur",
        StartupScope::AllUsers => "tous",
        StartupScope::StartupFolder => "dossier",
    }
}

pub async fn run_startup(args: StartupArgs) -> Result<()> {
    let toolkit = build_toolkit();
    match args.command {
        StartupCommand::List { json } => {
            let entries = toolkit.startup.list().await?;
            if json {
                return print_json(&entries);
            }
            let enabled = entries.iter().filter(|entry| entry.enabled).count();
            section(&format!(
                "{enabled} programme(s) actif(s) au démarrage sur {}",
                entries.len()
            ));
            for entry in &entries {
                println!(
                    "  {} {:<32} {:<12} {}",
                    on_off(entry.enabled),
                    entry.id,
                    scope_label(entry.scope),
                    entry.name
                );
            }
            println!();
        }
        StartupCommand::Enable { id } => {
            toolkit.startup.set_enabled(&id, true).await?;
            println!("✔ « {id} » sera lancé au prochain démarrage.");
        }
        StartupCommand::Disable { id } => {
            toolkit.startup.set_enabled(&id, false).await?;
            println!(
                "✔ « {id} » ne sera plus lancé au démarrage (wg startup enable {id} pour annuler)."
            );
        }
    }
    Ok(())
}

#[derive(Args)]
pub struct AppsArgs {
    #[command(subcommand)]
    pub command: AppsCommand,
}

#[derive(Subcommand)]
pub enum AppsCommand {
    /// Liste les applications installées, les plus lourdes d'abord.
    List {
        /// Filtre sur le nom ou l'éditeur.
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Lance le désinstalleur officiel de l'application.
    Uninstall {
        id: String,
        #[arg(long)]
        yes: bool,
    },
}

pub async fn run_apps(args: AppsArgs) -> Result<()> {
    let toolkit = build_toolkit();
    match args.command {
        AppsCommand::List { search, json } => {
            let needle = search.map(|value| value.to_lowercase());
            let apps: Vec<_> = toolkit
                .apps
                .list()
                .await?
                .into_iter()
                .filter(|app| {
                    needle.as_ref().is_none_or(|needle| {
                        app.name.to_lowercase().contains(needle)
                            || app
                                .publisher
                                .as_ref()
                                .is_some_and(|publisher| publisher.to_lowercase().contains(needle))
                    })
                })
                .collect();
            if json {
                return print_json(&apps);
            }
            section(&format!("{} application(s)", apps.len()));
            for app in &apps {
                println!(
                    "  {:>10}  {:<7} {}  [{}]",
                    app.estimated_size_bytes
                        .map(human)
                        .unwrap_or_else(|| "—".to_string()),
                    match app.kind {
                        AppKind::Desktop => "bureau",
                        AppKind::Store => "store",
                    },
                    app.name,
                    app.id
                );
            }
            println!();
        }
        AppsCommand::Uninstall { id, yes } => {
            let app = toolkit
                .apps
                .list()
                .await?
                .into_iter()
                .find(|app| app.id == id)
                .ok_or_else(|| anyhow!("application inconnue « {id} » — voir wg apps list"))?;
            if confirm(&format!("Désinstaller « {} » ?", app.name), yes)? {
                toolkit.apps.uninstall(&id).await?;
                println!("✔ Désinstalleur de « {} » lancé.", app.name);
            }
        }
    }
    Ok(())
}

#[derive(Args)]
pub struct ServicesArgs {
    #[command(subcommand)]
    pub command: ServicesCommand,
}

#[derive(Subcommand)]
pub enum ServicesCommand {
    /// Liste les services Windows (les services optionnels d'abord).
    List {
        /// N'affiche que les services désactivables sans risque.
        #[arg(long)]
        optional: bool,
        #[arg(long)]
        json: bool,
    },
    /// Change le mode de démarrage d'un service optionnel : automatic | manual | disabled.
    Set { name: String, mode: String },
}

fn mode_label(mode: ServiceStartMode) -> &'static str {
    match mode {
        ServiceStartMode::Automatic => "automatique",
        ServiceStartMode::Manual => "manuel",
        ServiceStartMode::Disabled => "désactivé",
        ServiceStartMode::Other => "autre",
    }
}

pub async fn run_services(args: ServicesArgs) -> Result<()> {
    let toolkit = build_toolkit();
    match args.command {
        ServicesCommand::List { optional, json } => {
            let services = toolkit.services.list(optional).await?;
            if json {
                return print_json(&services);
            }
            section(&format!("{} service(s)", services.len()));
            for service in &services {
                println!(
                    "  {} {:<22} {:<12} {}{}",
                    if service.status == ServiceStatus::Running {
                        "▶"
                    } else {
                        "■"
                    },
                    service.name,
                    mode_label(service.start_mode),
                    service.display_name,
                    service
                        .hint
                        .as_deref()
                        .map(|hint| format!(" — {hint}"))
                        .unwrap_or_default()
                );
            }
            println!();
        }
        ServicesCommand::Set { name, mode } => {
            let mode = ServiceStartMode::from_slug(&mode).ok_or_else(|| {
                anyhow!("mode inconnu « {mode} » (automatic | manual | disabled)")
            })?;
            toolkit.services.set_start_mode(&name, mode).await?;
            println!("✔ {name} : démarrage {}.", mode_label(mode));
        }
    }
    Ok(())
}

#[derive(Args)]
pub struct JournalArgs {
    /// Nombre d'entrées affichées (les plus récentes).
    #[arg(long, default_value_t = 30)]
    pub limit: usize,
    #[arg(long)]
    pub json: bool,
}

pub async fn run_journal(args: JournalArgs) -> Result<()> {
    let mut entries = build_toolkit().journal()?;
    entries.truncate(args.limit);
    if args.json {
        return print_json(&entries);
    }
    section("Journal des actions");
    for entry in &entries {
        println!(
            "  {} {} {:<14} {:<26} {}{}",
            entry.executed_at.format("%Y-%m-%d %H:%M"),
            if entry.success { "✔" } else { "✖" },
            format!("{:?}", entry.kind).to_lowercase(),
            entry.target_id,
            entry.detail,
            entry
                .freed_bytes
                .map(|bytes| format!(" · {}", human(bytes)))
                .unwrap_or_default()
        );
    }
    println!();
    Ok(())
}
