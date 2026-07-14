//! `xtask generate-fixtures` (docs/06-roadmap.md Phase 0) : génère une arborescence synthétique pour un
//! preset nommé et rapporte le nombre d'entrées effectivement produites (en la scannant), pour prouver
//! que le générateur respecte bien le compte attendu plutôt que de se fier au seul paramètre d'entrée.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use anyhow::{Context, Result};
use async_trait::async_trait;
use clap::Args as ClapArgs;
use wg_domain::entities::ScanOptions;
use wg_domain::events::ScanEvent;
use wg_domain::ports::{FileSystemPort, ScanEventSink};
use wg_domain::{CancellationToken, DomainError};
use wg_testkit::{fixture_presets, synthetic_tree};

#[derive(ClapArgs)]
pub struct Args {
    /// Preset à générer : small (10k), medium (100k), large (1M), xlarge (10M).
    #[arg(long)]
    pub preset: String,

    /// Matérialise l'arborescence sur disque réel plutôt qu'en mémoire (répertoires + fichiers creux,
    /// sans liens symboliques ni permissions restreintes — voir docs/07-tests-acceptation.md §4.2).
    #[arg(long, default_value_t = false)]
    pub on_disk: bool,

    /// Répertoire de sortie pour `--on-disk` (par défaut `tests/fixtures/generated/<preset>`).
    #[arg(long)]
    pub output: Option<PathBuf>,
}

pub fn run(args: Args) -> Result<()> {
    let preset = fixture_presets::by_name(&args.preset)
        .with_context(|| format!("preset inconnu : '{}'", args.preset))?;
    let spec = preset.spec("root");

    if args.on_disk {
        let output = args
            .output
            .unwrap_or_else(|| PathBuf::from("tests/fixtures/generated").join(preset.name));
        let count = synthetic_tree::materialize_on_disk(&spec, &output)?;
        println!(
            "generate-fixtures : preset '{}' matérialisé sur disque dans {} ({count} entrées)",
            preset.name,
            output.display()
        );
        return Ok(());
    }

    let runtime = tokio::runtime::Runtime::new().context("création du runtime Tokio")?;
    let counted = runtime.block_on(count_entries(&spec))?;

    println!(
        "generate-fixtures : preset '{}' généré en mémoire — {} entrées attendues, {} entrées comptées \
         par un scan complet.",
        preset.name, spec.entry_count, counted
    );

    if counted == 0 {
        anyhow::bail!(
            "le preset '{}' n'a produit aucune entrée scannée",
            preset.name
        );
    }

    Ok(())
}

struct CountingSink(Arc<AtomicU64>);

#[async_trait]
impl ScanEventSink for CountingSink {
    async fn send(&self, event: ScanEvent) -> Result<(), DomainError> {
        if let ScanEvent::Completed(stats) = event {
            self.0.store(
                stats.files_scanned + stats.directories_scanned,
                Ordering::SeqCst,
            );
        }
        Ok(())
    }
}

async fn count_entries(spec: &synthetic_tree::SyntheticTreeSpec) -> Result<u64> {
    let fs = synthetic_tree::build_in_memory(spec);
    let total = Arc::new(AtomicU64::new(0));

    fs.scan(
        std::slice::from_ref(&spec.root),
        &wg_domain::rules::RuleSet::default(),
        &ScanOptions::default(),
        CancellationToken::new(),
        Arc::new(CountingSink(total.clone())),
    )
    .await
    .map_err(|error| anyhow::anyhow!("échec du scan de comptage : {error}"))?;

    Ok(total.load(Ordering::SeqCst))
}
