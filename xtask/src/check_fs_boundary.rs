//! Fitness function (docs/02-architecture.md §4.6) : interdit `std::fs`/`tokio::fs`/`std::os::*::fs`
//! hors des crates d'infrastructure explicitement autorisées. Transforme la règle architecturale "le
//! domaine ne touche jamais le disque" en garde-fou vérifié à chaque commit, pas en discipline reposant
//! sur la seule vigilance des relecteurs.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use walkdir::WalkDir;

const RESTRICTED_CRATES: &[&str] = &["crates/wg-domain", "crates/wg-application"];

const FORBIDDEN_PATTERNS: &[&str] = &[
    "std::fs",
    "tokio::fs",
    "std::os::unix::fs",
    "std::os::windows::fs",
    "std::os::wasi::fs",
];

pub fn run() -> Result<()> {
    let workspace_root = workspace_root()?;
    let mut violations = Vec::new();

    for restricted_crate in RESTRICTED_CRATES {
        let src_dir = workspace_root.join(restricted_crate).join("src");
        if !src_dir.exists() {
            continue;
        }
        collect_violations(&src_dir, &mut violations)?;
    }

    if violations.is_empty() {
        println!(
            "check-fs-boundary : OK — aucun accès I/O direct détecté dans {}.",
            RESTRICTED_CRATES.join(", ")
        );
        Ok(())
    } else {
        for violation in &violations {
            eprintln!("{violation}");
        }
        anyhow::bail!(
            "check-fs-boundary : {} violation(s) détectée(s)",
            violations.len()
        );
    }
}

fn collect_violations(src_dir: &Path, violations: &mut Vec<String>) -> Result<()> {
    for entry in WalkDir::new(src_dir) {
        let entry = entry.context("lecture de l'arborescence source")?;
        if !entry.file_type().is_file() {
            continue;
        }
        if entry.path().extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }

        let contents = std::fs::read_to_string(entry.path())
            .with_context(|| format!("lecture de {}", entry.path().display()))?;

        for (line_index, line) in contents.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            for pattern in FORBIDDEN_PATTERNS {
                if line.contains(pattern) {
                    violations.push(format!(
                        "{}:{}: import interdit `{}` — le domaine/l'application ne doit jamais accéder \
                         directement au système de fichiers (docs/02-architecture.md §4.6)",
                        entry.path().display(),
                        line_index + 1,
                        pattern
                    ));
                }
            }
        }
    }
    Ok(())
}

fn workspace_root() -> Result<PathBuf> {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .context("xtask devrait avoir un répertoire parent (racine du workspace)")
}
