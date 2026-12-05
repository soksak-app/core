//! The application folder of Linux and its gzip tar release.

use std::path::{Path, PathBuf};

/// The name of the application in a release.
pub const APPLICATION: &str = "soksak";

/// The name of another application beside it.
pub const OTHER_APPLICATION: &str = "other";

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

/// Writes the gzip tar of the application `<parent>/soksak` to `<release>.tar.gz`, with the entry `soksak/` and the entries
/// under it, and returns its path.
pub fn write_release(parent: &Path, release: &Path) -> PathBuf {
    let mut name = release.as_os_str().to_owned();
    name.push(".tar.gz");
    let path = PathBuf::from(name);
    let file = std::fs::File::create(&path).expect("create the release");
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
    path
}

/// The start of the error of an apply whose running application `application` does not exist: the folder of the executable
/// is no application folder, so the apply fails before it reads the location.
pub fn unreadable_location_error(_application: &Path, executable: &Path) -> String {
    format!(
        "application update: {} does not run from an application bundle",
        executable.display()
    )
}
