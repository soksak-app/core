//! The application folder of Windows and its zip release (docs/spec/installation.md#application-forms).

use std::path::{Path, PathBuf};

/// The name of the application in a release.
pub const APPLICATION: &str = "soksak";

/// The name of another application beside it.
pub const OTHER_APPLICATION: &str = "other";

/// The file of an application that declares it: the file version, as on Linux.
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

/// The slash-separated paths of the files under folder, sorted, each with its path on the system.
fn files_under(folder: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = std::fs::read_dir(folder)
        .expect("read the application folder")
        .map(|entry| entry.expect("read an entry of the application folder"))
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = format!(
            "{prefix}/{}",
            entry.file_name().to_str().expect("a UTF-8 file name")
        );
        if entry.file_type().expect("the type of an entry").is_dir() {
            files.push((format!("{name}/"), entry.path()));
            files_under(&entry.path(), &name, files);
        } else {
            files.push((name, entry.path()));
        }
    }
}

/// Writes the zip of the application `<parent>/soksak` to `<release>.zip`, with the entry `soksak/` and the entries under it,
/// and returns its path. Windows keeps no file modes, so the entries carry none.
pub fn write_release(parent: &Path, release: &Path) -> PathBuf {
    let mut name = release.as_os_str().to_owned();
    name.push(".zip");
    let path = PathBuf::from(name);
    let file = std::fs::File::create(&path).expect("create the release");
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut files = vec![(format!("{APPLICATION}/"), parent.join(APPLICATION))];
    files_under(&parent.join(APPLICATION), APPLICATION, &mut files);
    for (entry, source) in files {
        if entry.ends_with('/') {
            writer
                .add_directory(entry, options)
                .expect("write a folder entry");
        } else {
            writer
                .start_file(entry, options)
                .expect("write a file entry");
            let mut content = std::fs::File::open(&source).expect("open a file of the application");
            std::io::copy(&mut content, &mut writer).expect("write the content of a file entry");
        }
    }
    writer.finish().expect("end the zip");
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
