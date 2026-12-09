// The parts of the service that each operating system provides: the wait for the signals and the changes of the service folder
// that end the service, and the random bytes of the token.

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

pub use system::random_bytes;
pub use watch::{Change, Watch};
