//! Mise en forme terminal partagée par les commandes de la boîte à outils : barres de proportion,
//! tableaux alignés, sortie JSON, confirmation unique.

use std::io::{BufRead, IsTerminal, Write};

use anyhow::Result;
use serde::Serialize;
use wg_domain::toolkit::health::HealthStatus;
use wg_domain::value_objects::FileSize;

pub fn print_json<T: Serialize + ?Sized>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

pub fn human(bytes: u64) -> String {
    FileSize::bytes(bytes).human_readable()
}

/// Barre de `width` caractères remplie à hauteur de `per_mille` / 1000.
pub fn bar(per_mille: u16, width: usize) -> String {
    let filled = (usize::from(per_mille.min(1000)) * width).div_ceil(1000);
    format!(
        "{}{}",
        "█".repeat(filled),
        "░".repeat(width - filled.min(width))
    )
}

pub fn status_mark(status: HealthStatus) -> &'static str {
    match status {
        HealthStatus::Good => "✔",
        HealthStatus::Unknown => "·",
        HealthStatus::Warning => "!",
        HealthStatus::Critical => "✖",
    }
}

pub fn on_off(enabled: bool) -> &'static str {
    if enabled {
        "[x]"
    } else {
        "[ ]"
    }
}

pub fn admin_mark(requires_admin: bool) -> &'static str {
    if requires_admin {
        " (admin)"
    } else {
        ""
    }
}

pub fn section(title: &str) {
    println!();
    println!("{title}");
    println!("{}", "─".repeat(title.chars().count().max(8)));
}

/// Confirmation unique avant une action qui modifie le système. `--yes` la saute ; hors terminal
/// interactif (script, CI) et sans `--yes`, la réponse est "non" — jamais d'action implicite.
pub fn confirm(question: &str, assume_yes: bool) -> Result<bool> {
    if assume_yes {
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() {
        println!("{question} → relancez avec --yes pour confirmer.");
        return Ok(false);
    }
    print!("{question} [o/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_lowercase().as_str(),
        "o" | "oui" | "y" | "yes"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_always_have_the_requested_width() {
        for per_mille in [0, 1, 500, 999, 1000, 5000] {
            assert_eq!(bar(per_mille, 20).chars().count(), 20);
        }
        assert_eq!(bar(500, 10), "█████░░░░░");
    }
}
