//! Adaptateurs de production pour `FileSystemPort`/`TrashPort` (docs/02-architecture.md §4.6).

pub mod dry_run_fs;
mod git_tracking;
pub mod mount_detection;
mod symlink_guard;
pub mod walk_parallel_fs;

pub use dry_run_fs::DryRunFileSystemDecorator;
pub use git_tracking::GitTrackingInspector;
pub use walk_parallel_fs::RealFileSystem;
