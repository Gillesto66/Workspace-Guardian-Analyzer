//! `wg ram` (alias `wg memoire`) : libérer de la RAM par la veille, le gel ou la fermeture d'applications,
//! et mode intelligent (docs/adr/0020). Une fermeture demande toujours un accord ; `--yes` sur `clean` ne
//! couvre que les mises en veille.

use anyhow::{anyhow, Result};
use clap::{Args, Subcommand};
use wg_application::use_cases::toolkit::{
    AppMemoryView, MemoryOverview, RamAction, RamActionKind, RamActionOutcome, RamReport,
    ToolkitUseCases,
};
use wg_domain::toolkit::memory::{
    AppSleepState, AutoPermission, CloseStatus, MemoryUsage, PlanAction, PlanReason, RamPlan,
    WindowState,
};

use super::output::{bar, confirm, human, print_json, section};
use crate::composition::build_toolkit;

#[derive(Args)]
pub struct RamArgs {
    #[command(subcommand)]
    pub command: Option<RamCommand>,
}

#[derive(Subcommand)]
pub enum RamCommand {
    /// Applications en cours, les plus gourmandes d'abord (par défaut).
    List {
        /// Affiche aussi les applications protégées et les plus légères.
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Met des applications en veille douce : RAM inactive rendue, application toujours utilisable.
    #[command(visible_alias = "veille")]
    Sleep {
        #[arg(required = true)]
        apps: Vec<String>,
        #[arg(long)]
        yes: bool,
    },
    /// Gèle des applications jusqu'à `wg ram wake` : elles ne répondent plus du tout entre-temps.
    #[command(visible_alias = "geler")]
    Freeze {
        #[arg(required = true)]
        apps: Vec<String>,
        #[arg(long)]
        yes: bool,
    },
    /// Réveille des applications en veille ou gelées.
    #[command(visible_alias = "reveiller")]
    Wake {
        #[arg(required_unless_present = "all")]
        apps: Vec<String>,
        #[arg(long)]
        all: bool,
    },
    /// Ferme des applications ; chacune peut demander d'enregistrer votre travail.
    #[command(visible_alias = "fermer")]
    Close {
        #[arg(required = true)]
        apps: Vec<String>,
        /// Termine l'application sans lui laisser enregistrer : le travail non enregistré est perdu.
        #[arg(long)]
        force: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Nettoyage intelligent : propose un plan, puis l'exécute après accord.
    #[command(visible_alias = "intelligent")]
    Clean {
        /// Accepte les mises en veille du plan. Les fermetures restent demandées une par une.
        #[arg(long)]
        yes: bool,
        /// Affiche le plan en JSON sans rien exécuter.
        #[arg(long)]
        json: bool,
    },
    /// Un passage automatique : n'agit qu'au-dessus du seuil et sur les applications autorisées.
    Auto {
        #[arg(long)]
        json: bool,
    },
    /// Autorisation du mode intelligent pour une application : always | ask | never.
    #[command(visible_alias = "autoriser")]
    Allow { app: String, permission: String },
    /// Affiche ou modifie le seuil et la surveillance de l'application de bureau.
    Settings {
        /// Seuil de déclenchement, en pourcentage de RAM utilisée (50 à 95).
        #[arg(long)]
        threshold: Option<u8>,
        /// Surveillance pendant que l'application de bureau est ouverte.
        #[arg(long)]
        watch: Option<bool>,
    },
}

const DEFAULT_ROWS: usize = 15;

pub async fn run(args: RamArgs) -> Result<()> {
    let toolkit = build_toolkit();
    match args.command.unwrap_or(RamCommand::List {
        all: false,
        json: false,
    }) {
        RamCommand::List { all, json } => {
            let overview = toolkit.memory.overview().await?;
            if json {
                return print_json(&overview);
            }
            print_overview(&overview, all);
            Ok(())
        }
        RamCommand::Sleep { apps, yes } => {
            let question = format!("Mettre en veille {} ?", apps.join(", "));
            act(&toolkit, &apps, RamActionKind::Sleep, &question, yes).await
        }
        RamCommand::Freeze { apps, yes } => {
            let question = format!(
                "Geler {} ? Ces applications ne répondront plus jusqu'à « wg ram wake ».",
                apps.join(", ")
            );
            act(&toolkit, &apps, RamActionKind::Freeze, &question, yes).await
        }
        RamCommand::Close { apps, force, yes } => {
            let (kind, question) = if force {
                (
                    RamActionKind::ForceClose,
                    format!(
                        "Forcer la fermeture de {} ? Le travail non enregistré sera perdu.",
                        apps.join(", ")
                    ),
                )
            } else {
                (
                    RamActionKind::Close,
                    format!("Fermer {} ?", apps.join(", ")),
                )
            };
            act(&toolkit, &apps, kind, &question, yes).await
        }
        RamCommand::Wake { apps, all } => {
            if all {
                let names = toolkit.memory.wake_all().await?;
                println!("✔ {} application(s) réveillée(s).", names.len());
            }
            for app in apps {
                toolkit.memory.wake(&app_id(&app)).await?;
                println!("✔ {app} réveillée.");
            }
            Ok(())
        }
        RamCommand::Clean { yes, json } => clean(&toolkit, yes, json).await,
        RamCommand::Auto { json } => {
            let report = toolkit.memory.auto_pass().await?;
            if json {
                return print_json(&report);
            }
            print_usage(report.usage);
            if !report.triggered {
                println!("  Sous le seuil : rien à faire.");
            }
            for outcome in &report.executed {
                print_outcome(outcome);
            }
            if let Some(plan) = &report.pending {
                print_plan(plan);
                println!("  Pour valider : wg ram clean");
            }
            Ok(())
        }
        RamCommand::Allow { app, permission } => {
            let permission = AutoPermission::from_slug(&permission).ok_or_else(|| {
                anyhow!("autorisation inconnue « {permission} » (always | ask | never)")
            })?;
            let id = app_id(&app);
            toolkit.memory.set_permission(&id, permission).await?;
            println!("✔ {id} : {}.", permission_label(permission));
            Ok(())
        }
        RamCommand::Settings { threshold, watch } => {
            let mut settings = toolkit.memory.settings()?;
            if threshold.is_some() || watch.is_some() {
                settings.threshold_percent = threshold.unwrap_or(settings.threshold_percent);
                settings.watch_enabled = watch.unwrap_or(settings.watch_enabled);
                toolkit.memory.set_settings(settings).await?;
            }
            println!(
                "Seuil : {} % · surveillance : {}",
                settings.threshold_percent,
                if settings.watch_enabled {
                    "activée"
                } else {
                    "désactivée"
                }
            );
            Ok(())
        }
    }
}

/// `chrome`, `Chrome.exe` → `chrome.exe`.
fn app_id(input: &str) -> String {
    let id = input.trim().to_lowercase();
    if id.ends_with(".exe") {
        id
    } else {
        format!("{id}.exe")
    }
}

async fn act(
    toolkit: &ToolkitUseCases,
    apps: &[String],
    kind: RamActionKind,
    question: &str,
    yes: bool,
) -> Result<()> {
    if !confirm(question, yes)? {
        return Ok(());
    }
    let actions: Vec<RamAction> = apps
        .iter()
        .map(|app| RamAction {
            app_id: app_id(app),
            kind,
        })
        .collect();
    finish(&toolkit.memory.apply(&actions).await?)
}

async fn clean(toolkit: &ToolkitUseCases, yes: bool, json: bool) -> Result<()> {
    let plan = toolkit.memory.plan().await?;
    if json {
        return print_json(&plan);
    }
    print_usage(plan.usage);
    print_plan(&plan);
    if plan.items.is_empty() {
        return Ok(());
    }

    let (sleeps, closes): (Vec<_>, Vec<_>) = plan
        .items
        .iter()
        .partition(|item| item.action == PlanAction::Sleep);
    let mut actions = Vec::new();
    if !sleeps.is_empty() {
        let question = format!("Mettre en veille {} application(s) ?", sleeps.len());
        if confirm(&question, yes)? {
            actions.extend(sleeps.iter().map(|item| RamAction {
                app_id: item.app_id.clone(),
                kind: RamActionKind::Sleep,
            }));
        }
    }
    for item in closes {
        if confirm(&format!("Fermer « {} » ?", item.name), false)? {
            actions.push(RamAction {
                app_id: item.app_id.clone(),
                kind: RamActionKind::Close,
            });
        }
    }
    if actions.is_empty() {
        return Ok(());
    }
    finish(&toolkit.memory.apply(&actions).await?)
}

/// Code de sortie non nul si une action n'a pas abouti : un script doit pouvoir le constater.
fn finish(report: &RamReport) -> Result<()> {
    for outcome in &report.outcomes {
        print_outcome(outcome);
    }
    println!(
        "  RAM utilisée : {} % → {} %",
        report.before.used_percent(),
        report.after.used_percent()
    );
    let failures = report
        .outcomes
        .iter()
        .filter(|outcome| !outcome.success)
        .count();
    if failures > 0 {
        return Err(anyhow!("{failures} action(s) non abouties"));
    }
    Ok(())
}

fn print_outcome(outcome: &RamActionOutcome) {
    if outcome.success {
        let done = match outcome.kind {
            RamActionKind::Sleep => "en veille",
            RamActionKind::Freeze => "gelée",
            RamActionKind::Close | RamActionKind::ForceClose => "fermée",
        };
        println!(
            "  ✔ {} {done} · {}",
            outcome.name,
            human(outcome.freed_bytes)
        );
        return;
    }
    let reason = match (outcome.close_status, &outcome.message) {
        (Some(CloseStatus::StillRunning), _) => {
            "toujours ouverte (enregistrement demandé ou réduite près de l'horloge) — --force pour \
             l'arrêter"
                .to_string()
        }
        (Some(CloseStatus::NoWindow), _) => {
            "aucune fenêtre à fermer — --force pour l'arrêter".to_string()
        }
        (_, Some(message)) => message.clone(),
        (_, None) => "échec".to_string(),
    };
    println!("  ✖ {} : {reason}", outcome.name);
}

fn print_usage(usage: MemoryUsage) {
    let percent = usage.used_percent();
    section("Mémoire vive");
    println!(
        "  {} {percent} % · {} utilisés sur {}",
        bar(u16::from(percent) * 10, 30),
        human(usage.used_bytes()),
        human(usage.total_bytes)
    );
}

fn print_overview(overview: &MemoryOverview, all: bool) {
    print_usage(overview.usage);
    let (protected, available): (Vec<_>, Vec<_>) = overview
        .apps
        .iter()
        .partition(|view| view.app.protection.is_some());
    section("Applications");
    let limit = if all { usize::MAX } else { DEFAULT_ROWS };
    for view in available.iter().take(limit) {
        print_app(view);
    }
    if available.len() > limit {
        println!(
            "  … {} autre(s) : wg ram list --all",
            available.len() - limit
        );
    }
    if all {
        section("Protégées (jamais modifiées)");
        for view in &protected {
            print_app(view);
        }
    } else {
        let bytes = protected.iter().map(|view| view.app.memory_bytes).sum();
        println!(
            "  {} application(s) protégée(s) · {}",
            protected.len(),
            human(bytes)
        );
    }
    println!();
}

fn print_app(view: &AppMemoryView) {
    let window = match view.app.window {
        WindowState::Foreground => "premier plan",
        WindowState::Visible => "ouverte",
        WindowState::Minimized => "réduite",
        WindowState::None => "arrière-plan",
    };
    let state = match view.state {
        AppSleepState::Awake => "",
        AppSleepState::Asleep => " · en veille",
        AppSleepState::Frozen => " · GELÉE",
    };
    let permission = if view.permission == AutoPermission::Ask {
        String::new()
    } else {
        format!(" · {}", permission_label(view.permission))
    };
    println!(
        "  {:>10}  {:<13} {}  [{}]{state}{permission}",
        human(view.app.memory_bytes),
        window,
        view.app.name,
        view.app.id
    );
}

fn print_plan(plan: &RamPlan) {
    section(&format!(
        "Plan intelligent · environ {} à libérer",
        human(plan.estimated_bytes)
    ));
    if plan.items.is_empty() {
        println!("  Aucune application inactive à proposer.");
    }
    for item in &plan.items {
        let action = match item.action {
            PlanAction::Sleep => "veille",
            PlanAction::Close => "fermer",
        };
        let reasons: Vec<&str> = item
            .reasons
            .iter()
            .map(|reason| match reason {
                PlanReason::HeavyMemory => "gourmande",
                PlanReason::Idle => "inactive",
                PlanReason::NoWindow => "sans fenêtre",
                PlanReason::Minimized => "réduite",
            })
            .collect();
        println!(
            "  {:>3}  {action}  {:>10}  {}  ({})",
            item.score,
            human(item.estimated_bytes),
            item.name,
            reasons.join(", ")
        );
    }
}

fn permission_label(permission: AutoPermission) -> &'static str {
    match permission {
        AutoPermission::Always => "veille automatique autorisée",
        AutoPermission::Ask => "demander à chaque fois",
        AutoPermission::Never => "jamais proposée",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_names_are_normalized_to_their_executable() {
        assert_eq!(app_id("Chrome"), "chrome.exe");
        assert_eq!(app_id(" chrome.EXE "), "chrome.exe");
    }
}
