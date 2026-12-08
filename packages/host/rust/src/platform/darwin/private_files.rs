//! Files and directories for the current user only. The permissions are set with the Unix mode.

use std::fs::{DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// Creates a missing directory at path with mode 0700. The permissions of an existing directory are not changed.
pub fn create_private_directories(path: &Path) -> Result<(), String> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Opens the file at path for appending. It is created with mode 0600 when it does not exist. The permissions of an
/// existing file are not changed.
pub fn append_private_file(path: &Path) -> Result<File, String> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Creates a new file with mode 0600 at path and opens it for writing. It is an AlreadyExists error when path already
/// exists.
pub fn create_private_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// Opens the existing file at path for reading and writing. A missing file is a NotFound error. Its contents and
/// permissions are not changed.
pub fn open_private_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).write(true).open(path)
}

/// Reports whether file is the file that path names now, which is the same device and inode. A path that does not
/// exist names no file.
pub fn is_named_file(file: &File, path: &Path) -> Result<bool, String> {
    use std::os::unix::fs::MetadataExt;
    let opened = file
        .metadata()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    match std::fs::metadata(path) {
        Ok(named) => Ok(opened.dev() == named.dev() && opened.ino() == named.ino()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// Takes flock(LOCK_EX|LOCK_NB) on file through std. A lock held by another open file is reported as false, not as an
/// error.
pub fn try_lock_file(file: &File) -> std::io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Replaces the content of the file at path with data. It is created with mode 0600 when it does not exist. The
/// permissions of an existing file are not changed.
pub fn write_private_file(path: &Path, data: &[u8]) -> Result<(), String> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut file| file.write_all(data))
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// The Unix mode of the file that metadata describes, its permission bits and the set-id and sticky bits.
pub fn file_mode(metadata: &std::fs::Metadata) -> u32 {
    metadata.permissions().mode() & 0o7777
}

/// Sets the Unix mode of the file or directory at path to mode.
pub fn set_file_mode(path: &Path, mode: u32) -> Result<(), String> {
    std::fs::set_permissions(path, Permissions::from_mode(mode)).map_err(|error| error.to_string())
}

/// Changes the permissions of the persistent service directory path to 0700.
pub fn secure_service_directory(path: &Path) -> Result<(), String> {
    std::fs::set_permissions(path, Permissions::from_mode(0o700)).map_err(|error| error.to_string())
}

/// Makes path, the sok of a configuration directory, a symbolic link to target, the sok of the application, replacing what
/// path held. The link is made as `.<name>-<pid>.tmp` in the folder of path and renamed over path, so a reader finds the
/// earlier entry or the new link and never no entry.
pub fn link_sok(path: &Path, target: &Path) -> Result<(), String> {
    let name = path
        .file_name()
        .ok_or_else(|| format!("{}: the path names no file", path.display()))?
        .to_string_lossy();
    let temporary = path.with_file_name(format!(".{name}-{}.tmp", std::process::id()));
    match std::fs::remove_file(&temporary) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(format!("{}: {error}", temporary.display())),
    }
    std::os::unix::fs::symlink(target, &temporary)
        .map_err(|error| format!("{}: {error}", temporary.display()))?;
    if let Err(error) = std::fs::rename(&temporary, path) {
        let text = format!("{}: {error}", path.display());
        return Err(match std::fs::remove_file(&temporary) {
            Ok(()) => text,
            Err(removal) => format!("{text}\n{}: {removal}", temporary.display()),
        });
    }
    Ok(())
}

/// Whether name is the name of the PATH of an environment: the exact name PATH, as the names of an environment of Unix are case
/// sensitive.
pub fn path_variable(name: &str) -> bool {
    name == "PATH"
}

/// The inode number of the file, from its stat record.
pub fn file_index(_path: &Path, metadata: &std::fs::Metadata) -> Result<u64, String> {
    Ok(std::os::unix::fs::MetadataExt::ino(metadata))
}
