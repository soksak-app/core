//! A directory of another user than the test, for the owner check of the home of the user PATH registration.

#![allow(dead_code)]

/// Fails: the owner check of the home of the user PATH registration is not implemented on Windows.
pub fn foreign_owner_directory(_parent: &std::path::Path) -> std::path::PathBuf {
    panic!("foreign_owner_directory is not implemented on windows")
}
