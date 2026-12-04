//! The application bundle of macOS and its zip release.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The name of the application in a release.
pub const APPLICATION: &str = "soksak.app";

/// The extension of the release file.
pub const RELEASE_EXTENSION: &str = "zip";

/// The file of an application that declares it: Contents/Info.plist.
pub fn declaration(application: &Path) -> PathBuf {
    application.join("Contents/Info.plist")
}

/// The folder that holds the executables of an application: Contents/MacOS.
pub fn executable_folder(application: &Path) -> PathBuf {
    application.join("Contents/MacOS")
}

/// The text of an Info.plist that declares the version.
pub fn version_declaration(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"#
    )
}

/// Writes the zip of the application `<parent>/soksak.app` to `release` with ditto, as the release build does.
pub fn write_release(parent: &Path, release: &Path) {
    let status = Command::new("ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(parent.join(APPLICATION))
        .arg(release)
        .status()
        .expect("run ditto");
    assert!(status.success(), "ditto ended with {status}");
}
