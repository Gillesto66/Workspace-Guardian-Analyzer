use serde::{Deserialize, Serialize};

/// Taille en octets. Newtype pour éviter la confusion avec d'autres `u64` (durées, compteurs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub struct FileSize(pub u64);

const UNITS: [&str; 5] = ["o", "Ko", "Mo", "Go", "To"];
const STEP: f64 = 1024.0;

impl FileSize {
    pub const ZERO: FileSize = FileSize(0);

    pub fn bytes(value: u64) -> Self {
        Self(value)
    }

    pub fn saturating_add(self, other: FileSize) -> FileSize {
        FileSize(self.0.saturating_add(other.0))
    }

    /// Formatage humain (o/Ko/Mo/Go/To), borné à l'unité la plus grande disponible.
    pub fn human_readable(&self) -> String {
        let mut value = self.0 as f64;
        let mut unit_index = 0;

        while value >= STEP && unit_index < UNITS.len() - 1 {
            value /= STEP;
            unit_index += 1;
        }

        if unit_index == 0 {
            format!("{} {}", self.0, UNITS[unit_index])
        } else {
            format!("{value:.2} {}", UNITS[unit_index])
        }
    }
}

impl std::fmt::Display for FileSize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.human_readable())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_readable_bytes_below_unit() {
        assert_eq!(FileSize(512).human_readable(), "512 o");
    }

    #[test]
    fn human_readable_exact_kilobyte_boundary() {
        assert_eq!(FileSize(1024).human_readable(), "1.00 Ko");
    }

    #[test]
    fn human_readable_gigabyte() {
        assert_eq!(FileSize(2 * 1024 * 1024 * 1024).human_readable(), "2.00 Go");
    }

    #[test]
    fn human_readable_terabyte_is_the_largest_unit() {
        let ten_petabytes = 10_u64.pow(15) * 10;
        assert!(FileSize(ten_petabytes).human_readable().ends_with("To"));
    }

    #[test]
    fn saturating_add_never_overflows() {
        let max = FileSize(u64::MAX);
        assert_eq!(max.saturating_add(FileSize(10)), max);
    }
}
