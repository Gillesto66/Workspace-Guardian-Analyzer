use serde::{Deserialize, Serialize};

/// Score de confiance de détection, toujours borné à `[0.0, 1.0]` par construction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Confidence(f32);

impl Confidence {
    pub fn new(value: f32) -> Self {
        Self(value.clamp(0.0, 1.0))
    }

    pub fn value(&self) -> f32 {
        self.0
    }
}

impl Default for Confidence {
    fn default() -> Self {
        Self::new(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_values_above_one() {
        assert_eq!(Confidence::new(1.5).value(), 1.0);
    }

    #[test]
    fn clamps_negative_values() {
        assert_eq!(Confidence::new(-0.2).value(), 0.0);
    }

    #[test]
    fn keeps_in_range_values_unchanged() {
        assert_eq!(Confidence::new(0.42).value(), 0.42);
    }
}
