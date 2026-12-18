//! `wg free` (alias `wg liberer`) : "Libérer de l'espace". Prévisualisation d'abord, une seule
//! confirmation, suppression, journalisation.

use anyhow::Result;
use clap::Args;
use wg_domain::toolkit::space::{total_size, SpaceTarget};

use super::output::{admin_mark, confirm, human, on_off, print_json, section};
use crate::composition::build_toolkit;

#[derive(Args)]
pub struct FreeArgs {
    /// Inclut les caches de développement retéléchargeables (npm, Gradle, NuGet, pip, Cargo…).
    #[arg(long)]
    pub dev: bool,

    /// Cibles à vider, séparées par des virgules (défaut : les cibles sûres pré-sélectionnées).
    #[arg(long, value_delimiter = ',')]
    pub targets: Vec<String>,

    /// Sélectionne toutes les cibles non vides, y compris celles à vérifier.
    #[arg(long, conflicts_with = "targets")]
    pub all: bool,

    /// Confirme sans question (scripts).
    #[arg(long)]
    pub yes: bool,

    /// Prévisualisation seule, en JSON. Aucune suppression.
    #[arg(long)]
    pub json: bool,
}

fn selection(targets: &[SpaceTarget], args: &FreeArgs) -> Vec<String> {
    if !args.targets.is_empty() {
        return args.targets.clone();
    }
    targets
        .iter()
        .filter(|target| {
            if args.all {
                target.size_bytes > 0
            } else {
                target.selected_by_default()
            }
        })
        .map(|target| target.id.clone())
        .collect()
}

pub async fn run(args: FreeArgs) -> Result<()> {
    let toolkit = build_toolkit();
    let targets = toolkit.free_space.preview(args.dev).await?;
    if args.json {
        return print_json(&targets);
    }

    let selected = selection(&targets, &args);
    section(&format!(
        "Espace récupérable : {} au total",
        human(total_size(&targets))
    ));
    for target in &targets {
        println!(
            "  {} {:<24} {:>10}  {}{}",
            on_off(selected.contains(&target.id)),
            target.id,
            human(target.size_bytes),
            target.label,
            admin_mark(target.requires_admin)
        );
    }

    let selected_bytes: u64 = targets
        .iter()
        .filter(|target| selected.contains(&target.id))
        .map(|target| target.size_bytes)
        .sum();
    if selected.is_empty() {
        println!("\n  Rien de sélectionné.");
        return Ok(());
    }
    println!();
    if !confirm(
        &format!(
            "Supprimer définitivement {} ({} cible(s)) ?",
            human(selected_bytes),
            selected.len()
        ),
        args.yes,
    )? {
        return Ok(());
    }

    let outcomes = toolkit.free_space.execute(&selected, args.dev).await?;
    section("Résultat");
    let mut freed = 0;
    for outcome in &outcomes {
        freed += outcome.freed_bytes;
        let detail = outcome.message.as_deref().unwrap_or("");
        println!(
            "  {} {:<24} {:>10} libérés  ({} ignoré(s) car en cours d'utilisation) {detail}",
            if outcome.success { "✔" } else { "✖" },
            outcome.target_id,
            human(outcome.freed_bytes),
            outcome.skipped_files
        );
    }
    println!("\n  Total libéré : {}\n", human(freed));
    Ok(())
}
