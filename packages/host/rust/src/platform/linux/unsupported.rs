//! The platform functions that are not implemented on Linux. Every function returns a "not implemented on linux"
//! error.

use crate::framework::PlatformWebview;

/// Returns an error that contains operation in its name.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on linux"))
}

pub fn register_input(_view: &PlatformWebview) -> Result<bool, String> {
    missing("input registration")
}
