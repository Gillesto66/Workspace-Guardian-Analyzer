//! `wg scan <path>` (docs/06-roadmap.md Phase 1/2) : sortie JSON des statistiques + candidats agrégés,
//! classifiés par le moteur de règles contextuelles quand un écosystème est reconnu (Phase 2), avec
//! repli sur un agrégat brut de taille sinon (Phase 1).

use std::path::PathBuf;

use anyhow::Result;
use clap::Args;
use serde::Serialize;

use wg_domain::entities::{CandidateOrigin, ScanOptions, ScanStats};
use wg_domain::value_objects::RiskLevel;
use wg_domain::CancellationToken;

use super::warn_omitted_candidates;
use crate::composition::build_container;

#[derive(Args)]
pub struct ScanArgs {
    /// Répertoire racine à scanner.
    pub path: PathBuf,

    /// Mode simulation : le scan lit réellement le disque, mais aucune écriture/suppression ne serait
    /// jamais exécutée par ce même adaptateur (docs/02 §4.6).
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Suit les liens symboliques (défaut : non, docs/01-risques-cas-limites.md §1).
    #[arg(long, default_value_t = false)]
    pub follow_symlinks: bool,

    /// Reprend depuis un point de reprise existant pour ce chemin s'il y en a un (Phase 7,
    /// docs/01-risques-cas-limites.md §7) — sans effet la première fois qu'un chemin est scanné.
    #[arg(long, default_value_t = false)]
    pub resume: bool,

    /// Active un plugin WASM Tier 2 par son identifiant (répétable, docs/adr/0009) — cherché dans
    /// `~/.config/workspace-guardian/plugins/` (ou équivalent par OS). Jamais activé implicitement :
    /// absent de cette liste, un plugin découvert reste inerte pour cette exécution.
    #[arg(long = "enable-plugin")]
    pub enable_plugin: Vec<String>,
}

#[derive(Serialize)]
struct ScanOutputJson {
    stats: ScanStats,
    candidates: Vec<CandidateJson>,
    omitted_candidates: u64,
}

#[derive(Serialize)]
struct CandidateJson {
    path: PathBuf,
    size_bytes: u64,
    size_human: String,
    risk: RiskLevel,
    origin: OriginJson,
    description: String,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum OriginJson {
    EcosystemRule {
        ecosystem_id: String,
        rule_target_id: String,
    },
    Heuristic {
        detector_id: String,
        matched_signal: String,
    },
    OrphanHeuristic {
        expected_ecosystem_id: String,
    },
    RawSizeAggregate,
    PluginRule {
        plugin_id: String,
        ecosystem_id: String,
        rule_target_id: String,
    },
    DuplicateContent {
        content_hash: String,
        duplicate_of: PathBuf,
    },
    SystemResidue {
        associated_app_name: Option<String>,
        evidence: String,
    },
    CustomRule {
        rule_id: String,
        rule_name: String,
    },
}

impl From<CandidateOrigin> for OriginJson {
    fn from(origin: CandidateOrigin) -> Self {
        match origin {
            CandidateOrigin::EcosystemRule {
                ecosystem_id,
                rule_target_id,
                ..
            } => OriginJson::EcosystemRule {
                ecosystem_id,
                rule_target_id,
            },
            CandidateOrigin::Heuristic {
                detector_id,
                matched_signal,
            } => OriginJson::Heuristic {
                detector_id,
                matched_signal,
            },
            CandidateOrigin::OrphanHeuristic {
                expected_ecosystem_id,
            } => OriginJson::OrphanHeuristic {
                expected_ecosystem_id,
            },
            CandidateOrigin::RawSizeAggregate => OriginJson::RawSizeAggregate,
            CandidateOrigin::PluginRule {
                plugin_id,
                ecosystem_id,
                rule_target_id,
                ..
            } => OriginJson::PluginRule {
                plugin_id,
                ecosystem_id,
                rule_target_id,
            },
            CandidateOrigin::DuplicateContent {
                content_hash,
                duplicate_of,
            } => OriginJson::DuplicateContent {
                content_hash,
                duplicate_of,
            },
            CandidateOrigin::SystemResidue {
                associated_app_name,
                evidence,
            } => OriginJson::SystemResidue {
                associated_app_name,
                evidence,
            },
            CandidateOrigin::CustomRule { rule_id, rule_name } => {
                OriginJson::CustomRule { rule_id, rule_name }
            }
        }
    }
}

pub async fn run(args: ScanArgs) -> Result<()> {
    let container = build_container(args.dry_run, args.enable_plugin.clone());

    let options = ScanOptions {
        follow_symlinks: args.follow_symlinks,
        dry_run: args.dry_run,
        ..ScanOptions::default()
    };

    let outcome = if args.resume {
        container
            .resume_scan
            .execute(
                vec![args.path.clone()],
                options,
                CancellationToken::new(),
                None,
            )
            .await?
    } else {
        container
            .scan_workspace
            .execute(vec![args.path.clone()], options, CancellationToken::new())
            .await?
    };

    warn_omitted_candidates(outcome.omitted_candidates);

    let output = ScanOutputJson {
        omitted_candidates: outcome.omitted_candidates,
        stats: outcome.session.stats,
        candidates: outcome
            .top_candidates
            .into_iter()
            .map(|candidate| CandidateJson {
                size_bytes: candidate.size.0,
                size_human: candidate.size.human_readable(),
                path: candidate.path,
                risk: candidate.risk,
                description: candidate.description,
                origin: candidate.origin.into(),
            })
            .collect(),
    };

    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
