//! "Peser un répertoire" (`wg size <dossier>`) : poids total et répartition par enfant direct.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryChildSize {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectorySizeReport {
    pub root: PathBuf,
    pub total_bytes: u64,
    pub file_count: u64,
    pub dir_count: u64,
    /// Entrées illisibles (permission refusée…) : comptées pour signaler un total potentiellement sous-
    /// estimé, jamais une erreur bloquante.
    pub inaccessible_count: u64,
    /// Enfants directs triés du plus lourd au plus léger.
    pub children: Vec<DirectoryChildSize>,
    pub elapsed_ms: u64,
}

/// Trie les enfants par poids décroissant (nom croissant en cas d'égalité, pour un ordre déterministe) et
/// ne conserve que les `limit` premiers.
pub fn rank_children(
    mut children: Vec<DirectoryChildSize>,
    limit: usize,
) -> Vec<DirectoryChildSize> {
    children.sort_by(|left, right| {
        right
            .size_bytes
            .cmp(&left.size_bytes)
            .then_with(|| left.name.cmp(&right.name))
    });
    children.truncate(limit);
    children
}

/// Part d'un enfant dans le total, en pour mille (précision suffisante pour une barre de progression sans
/// recourir aux flottants).
pub fn share_per_mille(part: u64, total: u64) -> u16 {
    if total == 0 {
        return 0;
    }
    let ratio = (u128::from(part) * 1000) / u128::from(total);
    u16::try_from(ratio.min(1000)).unwrap_or(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn child(name: &str, size: u64) -> DirectoryChildSize {
        DirectoryChildSize {
            name: name.to_string(),
            path: PathBuf::from(name),
            is_dir: true,
            size_bytes: size,
            file_count: 0,
        }
    }

    #[test]
    fn ranks_heaviest_first_and_truncates() {
        let ranked = rank_children(vec![child("a", 1), child("b", 30), child("c", 20)], 2);
        let names: Vec<&str> = ranked.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["b", "c"]);
    }

    #[test]
    fn ties_are_broken_by_name() {
        let ranked = rank_children(vec![child("z", 5), child("a", 5)], 10);
        assert_eq!(ranked[0].name, "a");
    }

    #[test]
    fn share_handles_empty_totals() {
        assert_eq!(share_per_mille(5, 0), 0);
        assert_eq!(share_per_mille(1, 4), 250);
    }
}
