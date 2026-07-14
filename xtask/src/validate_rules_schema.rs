//! `xtask validate-rules-schema` (docs/06-roadmap.md Phase 0/2) : valide chaque fichier
//! `rules/ecosystems/*.yaml` contre les mêmes contraintes que
//! `rules/schema/ecosystem-rule.schema.json`, via le chargeur réel `wg-infra-rules`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

pub fn run() -> Result<()> {
    let workspace_root = workspace_root()?;
    let ecosystems_dir = workspace_root.join("rules").join("ecosystems");

    let mut failures = Vec::new();
    let mut checked = 0usize;

    for entry in std::fs::read_dir(&ecosystems_dir)
        .with_context(|| format!("lecture de {}", ecosystems_dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yaml") {
            continue;
        }

        checked += 1;
        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("lecture de {}", path.display()))?;

        if let Err(error) = wg_infra_rules::yaml_loader::parse_ecosystem_rule(&contents) {
            failures.push(format!("{} : {error}", path.display()));
        }
    }

    if failures.is_empty() {
        println!(
            "validate-rules-schema : OK — {checked} fichier(s) validé(s) dans rules/ecosystems/."
        );
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("{failure}");
        }
        anyhow::bail!(
            "validate-rules-schema : {} fichier(s) invalide(s) sur {checked}",
            failures.len()
        );
    }
}

fn workspace_root() -> Result<PathBuf> {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("xtask devrait avoir un répertoire parent (racine du workspace)")
}
