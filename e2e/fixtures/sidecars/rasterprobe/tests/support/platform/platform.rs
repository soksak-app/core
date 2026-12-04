// The transfer images of the operating system as the tests read them: the image of each frame, from its envelope and the
// descriptor that came with its line.

#[cfg(target_os = "macos")]
#[path = "darwin/transfer.rs"]
mod transfer;

#[cfg(target_os = "linux")]
#[path = "linux/transfer.rs"]
mod transfer;

pub use transfer::*;
