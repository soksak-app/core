//! The application folder of Linux and its gzip tar release.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// The name of the application in a release.
pub const APPLICATION: &str = "soksak";

/// The extension of the release file.
pub const RELEASE_EXTENSION: &str = "tar.gz";

/// The file of an application that declares it: the file version.
pub fn declaration(application: &Path) -> PathBuf {
    application.join("version")
}

/// The folder that holds the executables of an application: the application folder itself.
pub fn executable_folder(application: &Path) -> PathBuf {
    application.to_path_buf()
}

/// The text of a version file that declares the version.
pub fn version_declaration(version: &str) -> String {
    format!("{version}\n")
}

/// Writes the gzip tar of the application `<parent>/soksak` to `release`, with the entry `soksak/` and the entries under it.
pub fn write_release(parent: &Path, release: &Path) {
    let file = std::fs::File::create(release).expect("create the release");
    let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
        file,
        flate2::Compression::default(),
    ));
    builder
        .append_dir_all(APPLICATION, parent.join(APPLICATION))
        .expect("write the release entries");
    builder
        .into_inner()
        .expect("end the tar")
        .finish()
        .expect("end the gzip stream");
}
