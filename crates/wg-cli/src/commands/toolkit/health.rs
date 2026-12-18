//! `wg health` (alias `wg verifier`) : "Vérifier l'état de mon PC".

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Args;
use wg_domain::toolkit::health::HealthReport;
use wg_infra_report::health_presentation::{
    check_label, generate, grade_label, measure_text, pack_command, pack_label, status_label,
};

use super::output::{bar, human, print_json, section, status_mark};
use crate::composition::build_toolkit;

#[derive(Args)]
pub struct HealthArgs {
    /// Sortie JSON (intégration scripts, supervision).
    #[arg(long)]
    pub json: bool,

    /// Écrit en plus une présentation animée autonome (HTML) du bilan.
    #[arg(long, value_name = "FICHIER")]
    pub presentation: Option<PathBuf>,

    /// Ouvre la présentation dans le navigateur une fois écrite.
    #[arg(long, requires = "presentation")]
    pub open: bool,
}

pub async fn run(args: HealthArgs) -> Result<()> {
    let report = build_toolkit().check_health.execute().await?;

    if let Some(path) = &args.presentation {
        std::fs::write(path, generate(&report)?)
            .with_context(|| format!("écriture de {}", path.display()))?;
        if !args.json {
            println!("Présentation écrite : {}", path.display());
        }
        if args.open {
            open_in_browser(path)?;
        }
    }

    if args.json {
        return print_json(&report);
    }
    print_report(&report);
    Ok(())
}

fn print_report(report: &HealthReport) {
    let snapshot = &report.snapshot;
    println!();
    println!(
        "  {}  {}/100  {}",
        bar(u16::from(report.score) * 10, 20),
        report.score,
        grade_label(report.grade)
    );
    println!("  {} — {}", snapshot.hostname, snapshot.os_name);

    section("Système");
    println!(
        "  Processeur  {} ({} cœurs, {:.0} %)",
        snapshot.cpu_brand, snapshot.cpu_cores, snapshot.cpu_usage_percent
    );
    println!(
        "  Mémoire     {} / {} ({} %)",
        human(snapshot.memory_used_bytes),
        human(snapshot.memory_total_bytes),
        snapshot.memory_used_percent()
    );
    for disk in &snapshot.disks {
        let used_per_mille = u16::from(100 - disk.free_percent()) * 10;
        println!(
            "  Disque {:<5} {} {} libres sur {}",
            disk.mount_point,
            bar(used_per_mille, 16),
            human(disk.available_bytes),
            human(disk.total_bytes)
        );
    }

    section("Contrôles");
    for check in &report.checks {
        println!(
            "  {} {:<38} {:<16} {}",
            status_mark(check.status),
            check_label(check.id),
            measure_text(&check.measure),
            status_label(check.status)
        );
    }

    let recommendations = &report.recommendations;
    section("Recommandations");
    if recommendations.is_empty() {
        println!("  Rien à corriger.");
    }
    for reco in recommendations {
        let checks: Vec<&str> = reco.checks.iter().map(|id| check_label(*id)).collect();
        println!(
            "  → {:<26} {:<36} ({})",
            pack_label(reco.pack),
            pack_command(reco.pack),
            checks.join(", ")
        );
    }
    println!();
}

fn open_in_browser(path: &std::path::Path) -> Result<()> {
    let path = path.to_string_lossy().into_owned();
    let status = if cfg!(windows) {
        std::process::Command::new("cmd")
            .args(["/c", "start", "", &path])
            .status()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(&path).status()
    } else {
        std::process::Command::new("xdg-open").arg(&path).status()
    };
    status.context("ouverture du navigateur")?;
    Ok(())
}
