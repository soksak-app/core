// Selects the platform figures of the record of a test process that a signal ended (support/signal_end.rs).
#[cfg(target_os = "macos")]
#[path = "darwin/signal_end.rs"]
mod selected;
#[cfg(target_os = "linux")]
#[path = "linux/signal_end.rs"]
mod selected;

pub use selected::MAX_RESIDENT_UNIT_BYTES;
