//! The application folder of Linux and its release (docs/spec/installation.md#application-forms). The folder holds the
//! executable `sok-<host>`, `sok`, the shared object of packages/native, the pages of an application that reads them at run
//! time, and the file `version`; the release is the gzip tar of the folder.

use std::path::{Path, PathBuf};

/// The file of the application folder that declares its core version and marks the folder as an application.
const VERSION_FILE: &str = "version";

/// The prefix of the name of the executable of the application, `sok-<host>`.
const EXECUTABLE_PREFIX: &str = "sok-";

/// Whether the folder holds the regular file `version`. A path that does not exist, or that is a file, is no application folder.
pub fn is_application(path: &Path) -> Result<bool, String> {
    let file = path.join(VERSION_FILE);
    match std::fs::metadata(&file) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound
                || error.raw_os_error() == Some(libc::ENOTDIR) =>
        {
            Ok(false)
        }
        Err(error) => Err(crate::files::file_error(file.display(), &error)),
    }
}

/// The folder of the executable when that folder is an application folder.
pub fn executable_application(executable: &Path) -> Result<Option<PathBuf>, String> {
    let Some(folder) = executable.parent() else {
        return Ok(None);
    };
    Ok(is_application(folder)?.then(|| folder.to_path_buf()))
}

/// Reads the version of the file `version`, which holds the version and one newline.
pub fn version(folder: &Path) -> Result<String, String> {
    let file = folder.join(VERSION_FILE);
    let text = std::fs::read_to_string(&file)
        .map_err(|error| crate::files::file_error(file.display(), &error))?;
    match text.strip_suffix('\n') {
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

/// Extracts the gzip tar `release` into `folder`. It accepts only regular files and folders, rejects absolute names and `..`,
/// and gives each file mode 0755 when its entry has an execute bit and 0644 otherwise.
pub fn extract(release: &Path, folder: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let file = std::fs::File::open(release)
        .map_err(|error| crate::files::file_error(release.display(), &error))?;
    let read_error = |error: std::io::Error| format!("{}: {error}", release.display());
    let mut reader = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in reader.entries().map_err(read_error)? {
        let mut entry = entry.map_err(read_error)?;
        let raw = String::from_utf8(entry.path_bytes().into_owned())
            .map_err(|_| "release entry name is not UTF-8".to_string())?;
        // default: a trailing / only marks a folder entry, so the name is used unchanged when there is none.
        let name = raw.strip_suffix('/').unwrap_or(&raw);
        if name.is_empty() || name.starts_with('/') || name.split('/').any(|part| part == "..") {
            return Err(format!("release entry {raw} leaves the folder"));
        }
        let path = folder.join(name);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            std::fs::create_dir_all(&path)
                .map_err(|error| crate::files::file_error(path.display(), &error))?;
            continue;
        }
        if !kind.is_file() {
            return Err(format!(
                "release entry {raw} is neither a regular file nor a folder"
            ));
        }
        let mode = entry.header().mode().map_err(read_error)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| crate::files::file_error(parent.display(), &error))?;
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        std::io::copy(&mut entry, &mut file)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        let mode = if mode & 0o111 != 0 { 0o755 } else { 0o644 };
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
    }
    Ok(())
}

/// Copies the application folder `source` to `destination`, which must not exist: the folders and the regular files with their
/// modes, and the symbolic links as links. walkdir walks the folder; any other kind of entry is an error.
pub fn copy(source: &Path, destination: &Path) -> Result<(), String> {
    for entry in walkdir::WalkDir::new(source).follow_links(false) {
        let entry = entry.map_err(|error| format!("{}: {error}", source.display()))?;
        let relative = entry
            .path()
            .strip_prefix(source)
            .map_err(|error| format!("{}: {error}", entry.path().display()))?;
        let target = destination.join(relative);
        let kind = entry.file_type();
        let result = if kind.is_dir() {
            std::fs::create_dir(&target).and_then(|()| {
                let permissions = entry
                    .metadata()
                    .map_err(std::io::Error::other)?
                    .permissions();
                std::fs::set_permissions(&target, permissions)
            })
        } else if kind.is_file() {
            std::fs::copy(entry.path(), &target).map(drop)
        } else if kind.is_symlink() {
            std::fs::read_link(entry.path())
                .and_then(|link| std::os::unix::fs::symlink(link, &target))
        } else {
            return Err(format!(
                "{} is neither a regular file, a folder nor a symbolic link",
                entry.path().display()
            ));
        };
        result.map_err(|error| crate::files::file_error(target.display(), &error))?;
    }
    Ok(())
}

/// The executable of the application folder: the one file whose name begins with `sok-`.
fn executable(folder: &Path) -> Result<PathBuf, String> {
    let mut found = vec![];
    for entry in std::fs::read_dir(folder)
        .map_err(|error| crate::files::file_error(folder.display(), &error))?
    {
        let entry = entry.map_err(|error| crate::files::file_error(folder.display(), &error))?;
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(EXECUTABLE_PREFIX))
        {
            found.push(entry.path());
        }
    }
    match found.as_slice() {
        [executable] => Ok(executable.clone()),
        _ => Err(format!(
            "{}: the application folder holds {} executables sok-<host>, not one",
            folder.display(),
            found.len()
        )),
    }
}

/// The variables of the startup notification that ask the window manager or the compositor to activate the window of a started
/// application: `DESKTOP_STARTUP_ID` on X11 and `XDG_ACTIVATION_TOKEN` on Wayland. GTK reads them at its start and removes them
/// from its own environment.
const ACTIVATION_VARIABLES: [&str; 2] = ["DESKTOP_STARTUP_ID", "XDG_ACTIVATION_TOKEN"];

/// Starts the executable of the application folder with the arguments in a new session, with the standard input and output on
/// /dev/null and the standard error of sok. A start without activation removes the activation variables from the environment
/// of the application, so it asks for no activation and the window manager or the compositor keeps the active window; a start
/// with activation passes the environment of sok unchanged.
pub fn open(folder: &Path, arguments: &[String], activate: bool) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let executable = executable(folder)?;
    let mut command = std::process::Command::new(&executable);
    command
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit());
    if !activate {
        for variable in ACTIVATION_VARIABLES {
            command.env_remove(variable);
        }
    }
    // SAFETY: setsid is async-signal-safe and touches no memory of the parent, so it may run between fork and exec.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    // The application outlives sok, which ends after the update; the init process reaps it then.
    #[allow(clippy::zombie_processes)]
    let started = command.spawn();
    started.map(drop).map_err(|error| {
        format!(
            "start {}: {}",
            executable.display(),
            crate::files::os_reason(&error)
        )
    })
}
