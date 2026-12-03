//! The Linux selection of the platform module. The language host library has no Linux implementation, so `current` returns the
//! error of a system without an implementation, as `platform.Current()` of the Go library does.

use super::Platform;

/// Returns the error of a system without an implementation.
pub fn current() -> Result<&'static dyn Platform, String> {
    Err("no platform implementation is registered".into())
}

/// Runs body; Linux throws no Objective-C exception that ends the process.
pub fn end_on_exception<T>(body: impl FnOnce() -> T) -> T {
    body()
}
