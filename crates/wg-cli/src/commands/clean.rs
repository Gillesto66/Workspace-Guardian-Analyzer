//! `wg clean <path>` (docs/06-roadmap.md Phase 6) : scanne puis supprime les candidats éligibles via la
//! corbeille système (ou simule si `--dry-run`). Jamais de suppression automatique de candidats
//! ReviewRecommended/Advanced/HighRisk sans un opt-in explicite
//! (`--include-review-recommended`/`--include-advanced`/`--include-high-risk`) — l'équivalent, en CLI
//! headless sans écran de revue individuelle, de la confirmation obligatoire décrite en
//! docs/02-architecture.md §9. Sans `--yes`, affiche uniquement ce qui serait nettoyé, sans rien exécuter.

use std::collections::HashSet;
use std::path::PathBuf;

use anyhow::Result;
use clap::Args;

use wg_application::use_cases::CleanupRequest;
use wg_domain::entities::ScanOptions;
use wg_domain::value_objects::{DeletionStrategy, RiskLevel};
use wg_domain::CancellationToken;

use super::warn_omitted_candidates;
use crate::composition::build_container;

#[derive(Args)]
pub struct CleanArgs {
    /// Répertoire racine à scanner.
    pub path: PathBuf,

    /// Exécute réellement la suppression. Sans ce drapeau, affiche uniquement les candidats éligibles.
    #[arg(long, default_value_t = false)]
    pub yes: bool,

    /// Mode simulation : aucune écriture/suppression réelle n'est jamais exécutée, quel que soit `--yes`.
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Inclut les candidats de risque "ReviewRecommended" (nécessitent normalement une revue
    /// individuelle).
    #[arg(long, default_value_t = false)]
    pub include_review_recommended: bool,

    /// Inclut les candidats de risque "Advanced" (règle personnalisée/plugin, jamais sélectionnés par
    /// défaut).
    #[arg(long, default_value_t = false)]
    pub include_advanced: bool,

    /// Inclut les candidats de risque "HighRisk" (jamais sélectionnés par défaut).
    #[arg(long, default_value_t = false)]
    pub include_high_risk: bool,

    /// Active un plugin WASM Tier 2 par son identifiant (répétable, docs/adr/0009) — voir `wg scan
    /// --enable-plugin`.
    #[arg(long = "enable-plugin")]
    pub enable_plugin: Vec<String>,

    /// Suppression définitive explicite, contourne systématiquement la corbeille (V3 Axe 4). Nécessite
    /// toujours `--yes` en plus — jamais déclenché par erreur par un simple aperçu.
    #[arg(long, default_value_t = false)]
    pub permanent_delete: bool,
}

pub async fn run(args: CleanArgs) -> Result<()> {
    let container = build_container(args.dry_run, args.enable_plugin.clone());

    let options = ScanOptions {
        dry_run: args.dry_run,
        ..ScanOptions::default()
    };

    let outcome = container
        .scan_workspace
        .execute(vec![args.path.clone()], options, CancellationToken::new())
        .await?;

    warn_omitted_candidates(outcome.omitted_candidates);

    let eligible: Vec<_> = outcome
        .top_candidates
        .into_iter()
        .filter(|candidate| match candidate.risk {
            RiskLevel::Safe => true,
            RiskLevel::ReviewRecommended => args.include_review_recommended,
            RiskLevel::Advanced => args.include_advanced,
            RiskLevel::HighRisk => args.include_high_risk,
        })
        .collect();

    if !args.yes {
        let preview = serde_json::to_string_pretty(&eligible)?;
        println!("{preview}");
        println!(
            "\n{} candidat(s) éligible(s) — relancer avec --yes pour exécuter la suppression.",
            eligible.len()
        );
        return Ok(());
    }

    // La revue individuelle obligatoire (docs/06 Phase 6) est ici incarnée par les drapeaux explicites
    // --include-review-recommended/--include-advanced/--include-high-risk : les cocher revient à endosser
    // cette revue pour tout le lot, faute d'écran de revue individuelle en CLI headless.
    let reviewed_candidate_ids: HashSet<_> =
        eligible.iter().map(|candidate| candidate.id).collect();

    let entry = container
        .execute_cleanup
        .execute(CleanupRequest {
            session_id: outcome.session.id,
            items: eligible,
            reviewed_candidate_ids,
            deletion_strategy: args
                .permanent_delete
                .then_some(DeletionStrategy::PermanentDelete),
        })
        .await?;

    println!("{}", serde_json::to_string_pretty(&entry)?);
    Ok(())
}
