mod cleanup_candidate;
mod entry_info;
mod scan_session;

pub use cleanup_candidate::{CandidateKind, CandidateOrigin, CleanupCandidate, CleanupCategory};
pub use entry_info::{EntryInfo, EntryKind, EntryMetadata};
pub use scan_session::{ScanCheckpoint, ScanOptions, ScanSession, ScanStats, ScanStatus};
