// The process table of the operating system that the sidecar reads for its process queries (docs/spec/sidecars.md#process-identity).

#[cfg(target_os = "macos")]
#[path = "darwin/process_table.rs"]
mod process_table;

#[cfg(target_os = "linux")]
#[path = "linux/process_table.rs"]
mod process_table;

pub use process_table::start_time;
