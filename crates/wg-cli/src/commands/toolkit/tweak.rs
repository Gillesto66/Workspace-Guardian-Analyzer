//! `wg tweak` (alias `wg reglages`) : réglages réversibles des packs Accélérer, Vie privée,
//! Personnaliser.

use anyhow::{anyhow, Result};
use clap::{Args, Subcommand};
use wg_domain::toolkit::actions::{ActionPack, TweakRequest};

use super::output::{admin_mark, on_off, print_json, section};
use crate::composition::build_toolkit;
use wg_infra_report::health_presentation::pack_label;

#[derive(Args)]
pub struct TweakArgs {
    #[command(subcommand)]
    pub command: TweakCommand,
}

#[derive(Subcommand)]
pub enum TweakCommand {
    /// Liste les réglages et leur état ([x] = actif).
    List {
        /// speed-up | privacy | personalize
        #[arg(long)]
        pack: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Active un ou plusieurs réglages (une seule invite administrateur pour tout le lot).
    Enable { ids: Vec<String> },
    /// Désactive un ou plusieurs réglages (retour au comportement Windows par défaut).
    Disable { ids: Vec<String> },
    /// Active tous les réglages recommandés d'un pack.
    Recommended {
        #[arg(long)]
        pack: String,
    },
    /// Annule la dernière modification d'un réglage (valeurs exactes d'avant, depuis le journal).
    Restore { id: String },
}

pub fn parse_pack(slug: &str) -> Result<ActionPack> {
    ActionPack::from_slug(slug).ok_or_else(|| {
        let known: Vec<&str> = ActionPack::ALL.iter().map(|pack| pack.slug()).collect();
        anyhow!("pack inconnu « {slug} » (attendu : {})", known.join(", "))
    })
}

fn requests(ids: Vec<String>, enabled: bool) -> Vec<TweakRequest> {
    ids.into_iter()
        .map(|tweak_id| TweakRequest { tweak_id, enabled })
        .collect()
}

pub async fn run(args: TweakArgs) -> Result<()> {
    let toolkit = build_toolkit();
    let tweaks = &toolkit.tweaks;
    match args.command {
        TweakCommand::List { pack, json } => {
            let pack = pack.as_deref().map(parse_pack).transpose()?;
            let states = tweaks.list(pack).await?;
            if json {
                return print_json(&states);
            }
            for pack in ActionPack::ALL {
                let in_pack: Vec<_> = states
                    .iter()
                    .filter(|state| state.descriptor.pack == pack)
                    .collect();
                if in_pack.is_empty() {
                    continue;
                }
                section(pack_label(pack));
                for state in in_pack {
                    let descriptor = &state.descriptor;
                    println!(
                        "  {} {:<28} {}{}{}",
                        on_off(state.enabled),
                        descriptor.id,
                        descriptor.label,
                        if descriptor.recommended { " ★" } else { "" },
                        admin_mark(descriptor.requires_admin)
                    );
                }
            }
            println!("\n  ★ recommandé · wg tweak enable <id> · wg tweak restore <id>\n");
        }
        TweakCommand::Enable { ids } => report(tweaks.apply(&requests(ids, true)).await?.len()),
        TweakCommand::Disable { ids } => report(tweaks.apply(&requests(ids, false)).await?.len()),
        TweakCommand::Recommended { pack } => {
            report(tweaks.apply_recommended(parse_pack(&pack)?).await?.len());
        }
        TweakCommand::Restore { id } => {
            tweaks.restore(&id).await?;
            println!("✔ « {id} » restauré à son état précédent.");
        }
    }
    Ok(())
}

fn report(count: usize) {
    if count == 0 {
        println!("Rien à modifier : tout est déjà appliqué.");
    } else {
        println!(
            "✔ {count} réglage(s) appliqué(s) et journalisé(s). Annulation : wg tweak restore <id>"
        );
    }
}
