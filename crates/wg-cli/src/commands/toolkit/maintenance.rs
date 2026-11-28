//! `wg maintenance` (alias `wg reparer`) : réparation système, réseau, alimentation, point de
//! restauration.

use anyhow::Result;
use clap::{Args, Subcommand};
use wg_domain::toolkit::actions::ActionPack;
use wg_infra_report::health_presentation::pack_label;

use super::output::{admin_mark, confirm, print_json, section};
use super::tweak::parse_pack;
use crate::composition::build_toolkit;

#[derive(Args)]
pub struct MaintenanceArgs {
    #[command(subcommand)]
    pub command: MaintenanceCommand,
}

#[derive(Subcommand)]
pub enum MaintenanceCommand {
    /// Liste les opérations disponibles.
    List {
        /// repair | speed-up | free-space | personalize
        #[arg(long)]
        pack: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Exécute une opération.
    Run {
        id: String,
        #[arg(long)]
        yes: bool,
    },
}

pub async fn run(args: MaintenanceArgs) -> Result<()> {
    let toolkit = build_toolkit();
    match args.command {
        MaintenanceCommand::List { pack, json } => {
            let pack = pack.as_deref().map(parse_pack).transpose()?;
            let actions = toolkit.maintenance.catalog(pack);
            if json {
                return print_json(&actions);
            }
            for pack in ActionPack::ALL {
                let in_pack: Vec<_> = actions
                    .iter()
                    .filter(|action| action.pack == pack)
                    .collect();
                if in_pack.is_empty() {
                    continue;
                }
                section(pack_label(pack));
                for action in in_pack {
                    println!(
                        "  {:<26} {}{}  (~{} s)",
                        action.id,
                        action.label,
                        admin_mark(action.requires_admin),
                        action.estimated_seconds
                    );
                }
            }
            println!("\n  wg maintenance run <id>\n");
        }
        MaintenanceCommand::Run { id, yes } => {
            let Some(action) = toolkit
                .maintenance
                .catalog(None)
                .into_iter()
                .find(|action| action.id == id)
            else {
                anyhow::bail!("opération inconnue « {id} » — voir wg maintenance list");
            };
            println!("{} — {}", action.label, action.description);
            if !confirm("Lancer maintenant ?", yes)? {
                return Ok(());
            }
            let outcome = toolkit.maintenance.run(&id).await?;
            println!("{}", outcome.output);
            println!(
                "{} {} en {} s{}",
                if outcome.success { "✔" } else { "✖" },
                action.label,
                outcome.duration_ms / 1000,
                if action.requires_restart && outcome.success {
                    " — redémarrez le PC pour terminer."
                } else {
                    ""
                }
            );
        }
    }
    Ok(())
}
