//! The application bundle of macOS and its zip release.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The name of the application in a release.
pub const APPLICATION: &str = "soksak.app";

/// The name of another application beside it.
pub const OTHER_APPLICATION: &str = "other.app";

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

/// Writes the zip of the application `<parent>/soksak.app` to `<release>.zip` with ditto, as the release build does, and
/// returns its path.
pub fn write_release(parent: &Path, release: &Path) -> PathBuf {
    let mut name = release.as_os_str().to_owned();
    name.push(".zip");
    let path = PathBuf::from(name);
    let status = Command::new("ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(parent.join(APPLICATION))
        .arg(&path)
        .status()
        .expect("run ditto");
    assert!(status.success(), "ditto ended with {status}");
    path
}

/// The start of the error of an apply whose running application `application`, which does not exist, holds the executable:
/// the platform cannot read the original location of the bundle.
pub fn unreadable_location_error(application: &Path, _executable: &Path) -> String {
    format!(
        "application update: {}: cannot read the original location of the bundle: SecTranslocateIsTranslocatedURL: ",
        application.display()
    )
}
