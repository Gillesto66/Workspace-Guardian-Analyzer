//! `wg profile export`/`wg profile import` (docs/09-roadmap-v2.md Phase 13, docs/adr/0011) : transporte le
//! profil utilisateur (favoris, exclusions, profils de scan, règles utilisateur personnelles) d'une
//! machine à l'autre via un unique fichier JSON versionné — jamais un service cloud propriétaire,
//! l'utilisateur reste seul responsable du transport (clé USB, dépôt Git privé, etc.).

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{Args, Subcommand};

use wg_domain::entities::SyncedProfile;
use wg_domain::ports::RulesRepositoryPort;
use wg_infra_rules::YamlRulesRepository;

use crate::composition::{build_profile_sync, user_rules_dir};

#[derive(Args)]
pub struct ProfileArgs {
    #[command(subcommand)]
    pub command: ProfileCommand,
}

#[derive(Subcommand)]
pub enum ProfileCommand {
    /// Exporte favoris/exclusions/profils de scan/règles utilisateur dans un fichier unique.
    Export {
        /// Fichier de sortie (JSON).
        output: PathBuf,
    },
    /// Importe un profil précédemment exporté — remplace favoris/exclusions/profils de scan locaux,
    /// ajoute/écrase les règles utilisateur par nom de fichier (jamais une purge du répertoire cible).
    Import {
        /// Fichier de profil à importer (JSON).
        input: PathBuf,
    },
}

pub async fn run(args: ProfileArgs) -> Result<()> {
    let rules_repository: Arc<dyn RulesRepositoryPort> =
        Arc::new(YamlRulesRepository::new(user_rules_dir()));
    let sync_profile = build_profile_sync(rules_repository);

    match args.command {
        ProfileCommand::Export { output } => {
            let profile = sync_profile.export()?;
            let json = serde_json::to_string_pretty(&profile)
                .context("sérialisation du profil en JSON")?;
            std::fs::write(&output, json)
                .with_context(|| format!("écriture du profil dans {}", output.display()))?;
            println!("Profil exporté dans {}", output.display());
        }
        ProfileCommand::Import { input } => {
            let contents = std::fs::read_to_string(&input)
                .with_context(|| format!("lecture de {}", input.display()))?;
            let profile: SyncedProfile = serde_json::from_str(&contents)
                .with_context(|| format!("fichier de profil invalide : {}", input.display()))?;
            sync_profile.import(profile)?;
            println!("Profil importé depuis {}", input.display());
        }
    }

    Ok(())
}
