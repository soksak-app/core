// The process table of the operating system that the tests read to find the processes of the sidecar.

#[cfg(target_os = "macos")]
#[path = "darwin/process_table.rs"]
mod process_table;

#[cfg(target_os = "linux")]
#[path = "linux/process_table.rs"]
mod process_table;

pub use process_table::*;
