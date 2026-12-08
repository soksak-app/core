//! The application folder of Windows and its zip release (docs/spec/installation.md#application-forms).

#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// The name of the application in a release.
pub const APPLICATION: &str = "soksak";

/// The extension of the release file.
pub const RELEASE_EXTENSION: &str = "zip";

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

/// The slash-separated paths of the entries under folder, sorted, each with its path on the system; a folder ends with /.
fn entries_under(folder: &Path, prefix: &str, entries: &mut Vec<(String, PathBuf)>) {
    let mut children: Vec<_> = std::fs::read_dir(folder)
        .expect("read the application folder")
        .map(|entry| entry.expect("read an entry of the application folder"))
        .collect();
    children.sort_by_key(|entry| entry.file_name());
    for child in children {
        let name = format!(
            "{prefix}/{}",
            child.file_name().to_str().expect("a UTF-8 file name")
        );
        if child.file_type().expect("the type of an entry").is_dir() {
            entries.push((format!("{name}/"), child.path()));
            entries_under(&child.path(), &name, entries);
        } else {
            entries.push((name, child.path()));
        }
    }
}

/// Writes the zip of the application `<parent>/soksak` to `release`, with the entry `soksak/` and the entries under it.
/// Windows keeps no file modes, so the entries carry none.
pub fn write_release(parent: &Path, release: &Path) {
    let file = std::fs::File::create(release).expect("create the release");
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut entries = vec![(format!("{APPLICATION}/"), parent.join(APPLICATION))];
    entries_under(&parent.join(APPLICATION), APPLICATION, &mut entries);
    for (entry, source) in entries {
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
}
