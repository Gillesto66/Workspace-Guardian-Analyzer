//! `wg size <dossier>` (alias `wg poids`) : poids d'un répertoire et de ses enfants directs.

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use wg_domain::toolkit::directory_size::share_per_mille;

use super::output::{bar, human, print_json};
use crate::composition::build_toolkit;

#[derive(Args)]
pub struct SizeArgs {
    /// Répertoire à peser (défaut : répertoire courant).
    #[arg(default_value = ".")]
    pub path: PathBuf,

    /// Nombre d'enfants affichés, du plus lourd au plus léger.
    #[arg(long, default_value_t = 15)]
    pub top: usize,

    #[arg(long)]
    pub json: bool,
}

pub async fn run(args: SizeArgs) -> Result<()> {
    let root = std::path::absolute(&args.path).unwrap_or(args.path);
    let report = build_toolkit()
        .measure_directory
        .execute(&root, args.top)
        .await?;
    if args.json {
        return print_json(&report);
    }

    println!();
    println!("  {}", report.root.display());
    println!(
        "  {}  ·  {} fichiers  ·  {} dossiers  ·  {} ms",
        human(report.total_bytes),
        report.file_count,
        report.dir_count,
        report.elapsed_ms
    );
    if report.inaccessible_count > 0 {
        println!(
            "  {} élément(s) inaccessible(s) : total potentiellement sous-estimé.",
            report.inaccessible_count
        );
    }
    println!();
    for child in &report.children {
        let share = share_per_mille(child.size_bytes, report.total_bytes);
        println!(
            "  {} {:>10}  {:>5.1} %  {}{}",
            bar(share, 20),
            human(child.size_bytes),
            f64::from(share) / 10.0,
            child.name,
            if child.is_dir { "\\" } else { "" }
        );
    }
    println!();
    Ok(())
}
