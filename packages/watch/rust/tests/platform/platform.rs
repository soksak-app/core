//! The operating system specific parts of the runner of the file watch cases: the count of the open descriptors of the process
//! and the soft limit of open descriptors that a case sets. Each `platform/<os>/` module implements them for its operating system.

#[cfg(target_os = "macos")]
#[path = "darwin/darwin.rs"]
mod darwin;
#[cfg(target_os = "linux")]
#[path = "linux/linux.rs"]
mod linux;
#[cfg(target_os = "windows")]
#[path = "windows/windows.rs"]
mod windows;

#[cfg(target_os = "macos")]
use darwin as current;
#[cfg(target_os = "linux")]
use linux as current;
#[cfg(target_os = "windows")]
use windows as current;

pub use current::Saved;

/// Counts the open descriptors of the process.
pub fn descriptor_count() -> Result<usize, String> {
    current::descriptor_count()
}

/// Sets the soft limit of open descriptors of the process and returns the limit before.
pub fn limit_descriptors(limit: u64) -> Result<Saved, String> {
    current::limit_descriptors(limit)
}

/// Restores the limit that `limit_descriptors` returned.
pub fn restore_descriptors(saved: Saved) -> Result<(), String> {
    current::restore_descriptors(saved)
}
