//! The application folder of Windows and its release (docs/spec/installation.md#application-forms). The folder holds the
//! executable `sok-<host>.exe`, `sok.exe`, the pages of an application that reads them at run time, and the file `version`
//! of the Linux form; the release is the zip of the folder.

use std::path::{Path, PathBuf};

/// The file of the application folder that declares its core version and marks the folder as an application.
const VERSION_FILE: &str = "version";

/// The flag of an encrypted entry and the flag of a UTF-8 name (APPNOTE.TXT 4.4.4), and FILE_ATTRIBUTE_REPARSE_POINT in the
/// external attributes of an entry that a Windows creator wrote.
const FLAG_ENCRYPTED: u16 = 0x1;
const FLAG_UTF8: u16 = 0x800;
const ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// The type bits of a Unix mode, and the types of a regular file and of a folder.
const UNIX_TYPE: u32 = 0o170000;
const UNIX_REGULAR: u32 = 0o100000;
const UNIX_FOLDER: u32 = 0o040000;

/// Whether the folder holds the regular file `version`. A path that does not exist, or that is a file, is no application
/// folder.
pub fn is_bundle(path: &Path) -> Result<bool, String> {
    let file = path.join(VERSION_FILE);
    match std::fs::metadata(&file) {
        Ok(metadata) => Ok(metadata.is_file()),
        // A missing file and a path under a file both answer ERROR_PATH_NOT_FOUND or ERROR_FILE_NOT_FOUND.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(crate::files::file_error(file.display(), &error)),
    }
}

/// The folder of the executable when that folder is an application folder.
pub fn executable_bundle(executable: &Path) -> Result<Option<PathBuf>, String> {
    let Some(folder) = executable.parent() else {
        return Ok(None);
    };
    Ok(is_bundle(folder)?.then(|| folder.to_path_buf()))
}

/// Reads the version of the file `version`, which holds the version and one newline.
pub fn bundle_version(bundle: &Path) -> Result<String, String> {
    let file = bundle.join(VERSION_FILE);
    let data =
        std::fs::read(&file).map_err(|error| crate::files::file_error(file.display(), &error))?;
    let text = String::from_utf8_lossy(&data);
    match std::str::from_utf8(&data)
        .ok()
        .and_then(|text| text.strip_suffix('\n'))
    {
        Some(version)
            if !version.is_empty()
                && !version
                    .chars()
                    .any(|character| character.is_whitespace() || character.is_control()) =>
        {
            Ok(version.to_string())
        }
        _ => Err(format!(
            "{}: the version file must hold the version and one newline, found {text:?}",
            file.display()
        )),
    }
}

/// Extracts the zip `release` into `folder`. It accepts only regular files and folders: it refuses a name that leaves the
/// folder or that Windows reads as a volume or a stream, an entry that is a symbolic link or another kind of file, an
/// encrypted entry, and a name outside ASCII whose code page the zip does not record. Windows keeps no file modes, so each
/// file takes the access of its folder.
pub fn extract_bundle(release: &Path, folder: &Path) -> Result<(), String> {
    let file = std::fs::File::open(release)
        .map_err(|error| crate::files::file_error(release.display(), &error))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|error| format!("{}: {error}", release.display()))?;
    for index in 0..archive.len() {
        let name = {
            let entry = archive
                .by_index_data(index)
                .map_err(|error| format!("{}: {error}", release.display()))?;
            let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
            check_entry(
                &name,
                entry.system(),
                entry.external_attributes(),
                entry.flags().as_u16(),
            )?;
            name
        };
        let relative = name.trim_end_matches('/');
        let path = folder.join(relative.replace('/', "\\"));
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("release entry {name}: {error}"))?;
        if name.ends_with('/') || entry.is_dir() {
            std::fs::create_dir_all(&path)
                .map_err(|error| crate::files::file_error(path.display(), &error))?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| crate::files::file_error(parent.display(), &error))?;
        }
        let mut target = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        std::io::copy(&mut entry, &mut target)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
    }
    Ok(())
}

/// Refuses an entry that the extraction does not accept, with the text of the Go host.
fn check_entry(name: &str, system: zip::System, attributes: u32, flags: u16) -> Result<(), String> {
    let relative = name.trim_end_matches('/');
    if relative.is_empty()
        || relative.starts_with('/')
        || relative.contains(['\\', ':'])
        || format!("/{relative}/").contains("/../")
    {
        return Err(format!("release entry {name} leaves the folder"));
    }
    let unix_mode = matches!(system, zip::System::Unix | zip::System::OsDarwin);
    let kind = (attributes >> 16) & UNIX_TYPE;
    let other_kind = if unix_mode {
        kind != 0 && kind != UNIX_REGULAR && kind != UNIX_FOLDER
    } else {
        attributes & ATTRIBUTE_REPARSE_POINT != 0
    };
    if other_kind {
        return Err(format!(
            "release entry {name} is neither a regular file nor a folder"
        ));
    }
    if flags & FLAG_ENCRYPTED != 0 {
        return Err(format!("release entry {name} is encrypted"));
    }
    if flags & FLAG_UTF8 == 0 && !name.is_ascii() {
        return Err(format!(
            "release entry {name} is named outside ASCII without the UTF-8 flag"
        ));
    }
    Ok(())
}

/// Copies the application folder `source` to `destination`, which must not exist: the folders and the regular files.
pub fn copy_bundle(source: &Path, destination: &Path) -> Result<(), String> {
    std::fs::create_dir(destination)
        .map_err(|error| crate::files::file_error(destination.display(), &error))?;
    let entries = std::fs::read_dir(source)
        .map_err(|error| crate::files::file_error(source.display(), &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| crate::files::file_error(source.display(), &error))?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let kind = entry
            .file_type()
            .map_err(|error| crate::files::file_error(from.display(), &error))?;
        if kind.is_dir() {
            copy_bundle(&from, &to)?;
        } else if kind.is_file() {
            std::fs::copy(&from, &to)
                .map_err(|error| crate::files::file_error(to.display(), &error))?;
        } else {
            return Err(format!(
                "{} is neither a regular file nor a folder",
                from.display()
            ));
        }
    }
    Ok(())
}
