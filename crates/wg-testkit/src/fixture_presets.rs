//! Presets nommés de workspaces synthétiques, réutilisés partout : tests d'intégration, benchmarks, CI
//! (docs/07-tests-acceptation.md §4.1).

use crate::synthetic_tree::SyntheticTreeSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub name: &'static str,
    pub entry_count: usize,
    pub max_depth: usize,
}

pub const SMALL: Preset = Preset {
    name: "small",
    entry_count: 10_000,
    max_depth: 6,
};
pub const MEDIUM: Preset = Preset {
    name: "medium",
    entry_count: 100_000,
    max_depth: 8,
};
pub const LARGE: Preset = Preset {
    name: "large",
    entry_count: 1_000_000,
    max_depth: 10,
};
pub const XLARGE: Preset = Preset {
    name: "xlarge",
    entry_count: 10_000_000,
    max_depth: 12,
};

pub const ALL: [Preset; 4] = [SMALL, MEDIUM, LARGE, XLARGE];

pub fn by_name(name: &str) -> Option<Preset> {
    ALL.into_iter().find(|preset| preset.name == name)
}

impl Preset {
    /// Seed fixe par preset : les benchmarks non-régressifs (docs/07 §4.3) doivent comparer des arbres
    /// strictement identiques d'un run à l'autre.
    pub fn spec(&self, root: impl Into<std::path::PathBuf>) -> SyntheticTreeSpec {
        SyntheticTreeSpec::new(root, self.entry_count, self.max_depth, 0xC0FF_EE00)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_name_resolves_known_presets() {
        assert_eq!(by_name("small"), Some(SMALL));
        assert_eq!(by_name("xlarge"), Some(XLARGE));
        assert_eq!(by_name("unknown"), None);
    }
}
