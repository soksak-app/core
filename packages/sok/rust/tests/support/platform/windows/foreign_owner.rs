//! A directory of another user than the test, for the owner check of the home of the user PATH registration.

#![allow(dead_code)]

/// The folder of Windows, %SystemRoot%, which TrustedInstaller owns and no account of a person, administrators included; the
/// parent is not used.
pub fn foreign_owner_directory(_parent: &std::path::Path) -> std::path::PathBuf {
    std::env::var_os("SystemRoot")
        .filter(|root| !root.is_empty())
        .map(std::path::PathBuf::from)
        .expect("%SystemRoot% of the test process is defined")
}
