// The parts of the service that each operating system provides: the transfer images of the frames, the wait for the signals and
// the changes of the service folder that end the service, the monotonic clock of the events and the random bytes of the tokens.

#[cfg(target_os = "macos")]
#[path = "darwin/transfer.rs"]
mod transfer;

#[cfg(target_os = "linux")]
#[path = "linux/transfer.rs"]
mod transfer;

#[cfg(target_os = "macos")]
#[path = "darwin/watch.rs"]
mod watch;

#[cfg(target_os = "linux")]
#[path = "linux/watch.rs"]
mod watch;

#[cfg(target_os = "macos")]
#[path = "darwin/system.rs"]
mod system;

#[cfg(target_os = "linux")]
#[path = "linux/system.rs"]
mod system;

pub use system::{monotonic_ns, random_bytes};
pub use transfer::Surface as Transfer;
pub use watch::{Change, Watch};
