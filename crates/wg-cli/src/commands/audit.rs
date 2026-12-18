//! `wg audit <path>` (docs/09-roadmap-v2.md Phase 12) : mode agent headless pensé pour un pipeline CI —
//! audite l'espace récupérable d'un runner et sort un rapport structuré (réutilise intégralement le
//! pipeline de `wg report`), jamais de suppression. Le seul comportement réellement nouveau est le code de
//! sortie : `0` sous le seuil (ou sans seuil fourni), `2` si `--threshold-bytes` est dépassé, `1` pour toute
//! erreur réelle (comportement `anyhow` déjà en vigueur pour `scan`/`report`/`clean`, inchangé).
//!
//! Aucune configuration TTY n'est requise : comme les 3 autres commandes, `wg audit` ne fait jamais de
//! prompt interactif (cohérent avec `clean --yes`) — le jalon "s'exécute sans configuration TTY" est
//! satisfait par construction, rien à ajouter ici.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Args;

use wg_domain::entities::ScanOptions;
use wg_domain::ports::ReportBranding;
use wg_domain::CancellationToken;

use super::warn_omitted_candidates;
use crate::commands::report::ReportFormatArg;
use crate::composition::build_container;

/// Seuil dépassé : l'audit a réussi mais signale un dépassement — distinct d'une erreur réelle (`1`),
/// convention déjà utilisée par `diff`/`grep` pour qu'un pipeline CI puisse distinguer les deux cas.
const EXIT_THRESHOLD_EXCEEDED: i32 = 2;
const EXIT_OK: i32 = 0;

#[derive(Args)]
pub struct AuditArgs {
    /// Répertoire racine à auditer.
    pub path: PathBuf,

    /// Format du rapport produit.
    #[arg(long, value_enum, default_value_t = ReportFormatArg::Json)]
    pub format: ReportFormatArg,

    /// Fichier de sortie. Sans cette option, le rapport est écrit sur la sortie standard.
    #[arg(long)]
    pub output: Option<PathBuf>,

    /// Mode simulation : le scan lit réellement le disque, mais aucune écriture/suppression ne serait
    /// jamais exécutée par ce même adaptateur (docs/02 §4.6) — un audit n'écrit jamais, ce flag n'a donc
    /// aucun effet observable ici, conservé pour la cohérence des arguments avec `scan`/`report`/`clean`.
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Suit les liens symboliques (défaut : non, docs/01-risques-cas-limites.md §1).
    #[arg(long, default_value_t = false)]
    pub follow_symlinks: bool,

    /// Active un plugin WASM Tier 2 par son identifiant (répétable, docs/adr/0009).
    #[arg(long = "enable-plugin")]
    pub enable_plugin: Vec<String>,

    /// Budget d'espace récupérable en octets. Si l'audit détecte plus que ce seuil, le processus se
    /// termine avec le code de sortie 2. Sans cette option, l'audit ne fait jamais échouer le processus
    /// (utile pour un rapport CI sans budget imposé).
    #[arg(long)]
    pub threshold_bytes: Option<u64>,
}

pub async fn run(args: AuditArgs) -> Result<i32> {
    let container = build_container(args.dry_run, args.enable_plugin.clone());

    let options = ScanOptions {
        follow_symlinks: args.follow_symlinks,
        dry_run: args.dry_run,
        ..ScanOptions::default()
    };

    let outcome = container
        .scan_workspace
        .execute(vec![args.path.clone()], options, CancellationToken::new())
        .await?;

    warn_omitted_candidates(outcome.omitted_candidates);

    let report = container.generate_report.execute_with_branding(
        args.format.into(),
        &outcome.session,
        &outcome.top_candidates,
        &ReportBranding::default(),
    )?;

    match &args.output {
        Some(path) => std::fs::write(path, &report)
            .with_context(|| format!("écriture du rapport dans {}", path.display()))?,
        None => println!("{report}"),
    }

    let reclaimable_bytes = outcome.session.stats.reclaimable_bytes;
    match args.threshold_bytes {
        Some(threshold) if reclaimable_bytes > threshold => {
            eprintln!(
                "wg audit : budget dépassé — {reclaimable_bytes} octets récupérables détectés, \
                 seuil {threshold} octets"
            );
            Ok(EXIT_THRESHOLD_EXCEEDED)
        }
        _ => Ok(EXIT_OK),
    }
}
