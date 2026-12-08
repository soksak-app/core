//! Reconciles the user PATH registration of the login shell, shared by the hosts (docs/spec/cli.md#user-path-registration). The
//! platform gives the folder of the setup record and the file operations that the standard library offers only per operating
//! system, and on a system with a user PATH variable the registration is an entry of that variable (user_path_variable.rs).

use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::TempDir;

use crate::files::file_error;
use crate::output::{replace_file, replace_file_mode};
use crate::platform;
use crate::registration::{find_on_path, registered_sok};
use crate::setup::{Environment, Part, Reason, State, require_writable_volume};

const START: &str = "# >>> soksak PATH >>>";
const END: &str = "# <<< soksak PATH <<<";
const POSIX: &str = "case \":${PATH-}:\" in\n  *\":$HOME/.local/bin:\"*) ;;\n  *) export PATH=\"${PATH:+$PATH:}$HOME/.local/bin\" ;;\nesac\n";
const FISH: &str = "fish_add_path --path --append \"$HOME/.local/bin\"\n";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Registration {
    format: u32,
    pub(crate) path: Preference,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Preference {
    enabled: bool,
    profiles: Vec<PathBuf>,
    /// The entries that the registration added to the user PATH variable, on a system that has one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) entries: Vec<PathBuf>,
}

impl Registration {
    fn read(file: &Path) -> Result<(Self, bool), String> {
        let Some(data) = regular(file)? else {
            return Ok((
                Self {
                    format: 1,
                    path: Preference {
                        enabled: true,
                        profiles: Vec::new(),
                        entries: Vec::new(),
                    },
                },
                false,
            ));
        };
        let invalid = || {
            let found = String::from_utf8_lossy(&data.bytes[..data.bytes.len().min(256)]);
            format!(
                "{}: expected user PATH registration format 1, found {found}",
                file.display()
            )
        };
        let record: Self = serde_json::from_slice(&data.bytes).map_err(|_| invalid())?;
        if record.format != 1 {
            return Err(invalid());
        }
        let mut seen = BTreeSet::new();
        if record
            .path
            .profiles
            .iter()
            .any(|profile| !profile.is_absolute() || !is_profile(profile) || !seen.insert(profile))
            || record
                .path
                .entries
                .iter()
                .any(|entry| !entry.is_absolute() || !seen.insert(entry))
        {
            return Err(invalid());
        }
        Ok((record, true))
    }

    pub(crate) fn write(&self, file: &Path) -> Result<(), String> {
        let mut bytes =
            serde_json::to_vec(self).map_err(|error| format!("{}: {error}", file.display()))?;
        bytes.push(b'\n');
        replace_file(file, &bytes)
    }
}

pub(crate) struct Paths {
    home: PathBuf,
    public: PathBuf,
    private: PathBuf,
    pub(crate) settings: PathBuf,
    /// The user PATH variable of the system, or None where the registration is a link and startup files.
    variable: Option<Box<dyn platform::UserPathVariable>>,
}

impl Paths {
    fn new(environment: &Environment) -> Result<Self, String> {
        let home = PathBuf::from(environment.home()?);
        if !home.is_absolute() {
            return Err(format!(
                "{} is not an absolute path: {}",
                platform::current()?.home_variable(),
                home.display()
            ));
        }
        let system = platform::current()?;
        let config = system.user_config_folder(&home, &environment.variables)?;
        Ok(Self {
            public: home.join(".local/bin/sok"),
            private: home.join(".local/share/soksak/sok"),
            settings: config.join("app.soksak").join("agent-setup.json"),
            variable: system.user_path_variable(),
            home,
        })
    }
}

fn conflict(path: &Path) -> String {
    format!(
        "{}: conflicts with soksak PATH registration",
        path.display()
    )
}

fn parent(path: &Path) -> Result<&Path, String> {
    path.parent()
        .ok_or_else(|| format!("{} has no parent folder", path.display()))
}

fn directory(path: &Path) -> Result<(), String> {
    platform::current()?.create_private_folders(path)
}

struct File {
    bytes: Vec<u8>,
    mode: Permissions,
}

fn regular(path: &Path) -> Result<Option<File>, String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let bytes = fs::read(path).map_err(|error| file_error(path.display(), &error))?;
            Ok(Some(File {
                bytes,
                mode: metadata.permissions(),
            }))
        }
        Ok(_) => Err(conflict(path)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(file_error(path.display(), &error)),
    }
}

enum Link {
    Missing,
    Target(PathBuf),
    Other,
}

fn link(path: &Path) -> Result<Link, String> {
    match fs::read_link(path) {
        Ok(target) => Ok(Link::Target(target)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Link::Missing),
        // An existing entry that readlink returns EINVAL for is not a symlink.
        Err(error) if error.kind() == ErrorKind::InvalidInput => Ok(Link::Other),
        Err(error) => Err(file_error(path.display(), &error)),
    }
}

fn is_sok(path: &Path) -> Result<bool, String> {
    Ok(path.is_absolute()
        && platform::current()?.program_name(path)?.as_deref() == Some("sok")
        && platform::current()?.registrable_sok(path)?)
}

fn remove(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(file_error(path.display(), &error)),
    }
}

fn is_profile(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some(
            ".zshrc"
                | ".bash_profile"
                | ".bash_login"
                | ".profile"
                | ".bashrc"
                | "soksak-path.fish"
        )
    )
}

fn profile_payload(path: &Path) -> &'static str {
    if path
        .file_name()
        .is_some_and(|name| name == "soksak-path.fish")
    {
        FISH
    } else {
        POSIX
    }
}

fn owned_block(path: &Path, text: &[u8]) -> Result<Option<std::ops::Range<usize>>, String> {
    use memchr::memmem::{find, find_iter};
    let modified = || format!("{}: contains a modified soksak PATH block", path.display());
    let Some(start) = find(text, START.as_bytes()) else {
        return if find(text, END.as_bytes()).is_none() {
            Ok(None)
        } else {
            Err(modified())
        };
    };
    if find_iter(text, START).count() != 1 || find_iter(text, END).count() != 1 {
        return Err(modified());
    }
    let block_start = match start {
        0 => 0,
        _ if text[start - 1] == b'\n' => start - 1,
        _ => return Err(modified()),
    };
    let block = format!("{START}\n{}{END}\n", profile_payload(path));
    if text[start..].starts_with(block.as_bytes()) {
        return Ok(Some(block_start..start + block.len()));
    }
    Err(modified())
}

fn insert_block(path: &Path) -> Result<bool, String> {
    let existing = regular(path)?;
    let mut bytes = Vec::new();
    let mut mode = None;
    if let Some(file) = existing {
        if owned_block(path, &file.bytes)?.is_some() {
            return Ok(false);
        }
        bytes = file.bytes;
        mode = Some(file.mode);
        bytes.push(b'\n');
    } else {
        directory(parent(path)?)?;
    }
    bytes.extend_from_slice(format!("{START}\n{}{END}\n", profile_payload(path)).as_bytes());
    match mode {
        Some(mode) => replace_file_mode(path, &bytes, mode)?,
        None => replace_file(path, &bytes)?,
    }
    Ok(true)
}

fn remove_block(path: &Path) -> Result<bool, String> {
    let Some(mut file) = regular(path)? else {
        return Ok(false);
    };
    let Some(mut block) = owned_block(path, &file.bytes)? else {
        return Ok(false);
    };
    if block.start == 0 && block.end == file.bytes.len() && file.bytes.starts_with(START.as_bytes())
    {
        remove(path)?;
    } else {
        // The separator that the block added is still needed if the user since appended another line.
        if block.start > 0
            && block.end < file.bytes.len()
            && file.bytes[block.start - 1] != b'\n'
            && file.bytes[block.end] != b'\n'
        {
            block.start += 1;
        }
        drop(file.bytes.drain(block));
        replace_file_mode(path, &file.bytes, file.mode)?;
    }
    Ok(true)
}

fn profiles(environment: &Environment, home: &Path, shell: &str) -> Result<Vec<PathBuf>, String> {
    let configured_folder = |variable: &str, default: &Path| -> Result<PathBuf, String> {
        let value = environment
            .variables
            .get(variable)
            .filter(|value| !value.is_empty());
        let path = value.map_or_else(|| default.to_path_buf(), PathBuf::from);
        if !path.is_absolute() {
            return Err(format!(
                "{variable} is not an absolute path: {}",
                path.display()
            ));
        }
        Ok(path)
    };
    match Path::new(shell).file_name().and_then(|part| part.to_str()) {
        Some("zsh") => Ok(vec![configured_folder("ZDOTDIR", home)?.join(".zshrc")]),
        Some("bash") => {
            let mut login = home.join(".bash_profile");
            for name in [".bash_profile", ".bash_login", ".profile"] {
                let path = home.join(name);
                match fs::symlink_metadata(&path) {
                    Ok(_) => {
                        login = path;
                        break;
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(file_error(path.display(), &error)),
                }
            }
            Ok(vec![login, home.join(".bashrc")])
        }
        // A login shell of these POSIX shells reads only ~/.profile of the home.
        Some("sh" | "dash" | "ksh" | "mksh") => Ok(vec![home.join(".profile")]),
        Some("fish") => {
            let directory = environment
                .variables
                .get("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                // default: a relative XDG_CONFIG_HOME does not specify an XDG configuration folder.
                .unwrap_or_else(|| home.join(".config"));
            Ok(vec![directory.join("fish/conf.d/soksak-path.fish")])
        }
        _ => Err(format!(
            "the login shell {shell} does not support soksak PATH registration"
        )),
    }
}

pub(crate) fn state(environment: &Environment) -> Result<Part, String> {
    let paths = Paths::new(environment)?;
    let (record, _) = Registration::read(&paths.settings)?;
    let mut part = Part {
        part: "path",
        file: paths.public.display().to_string(),
        state: State::Ok,
        step: String::new(),
        reason: None,
        error: None,
        changed: None,
        enabled: Some(record.path.enabled),
    };
    if paths.variable.is_some() {
        // default: the registration of a user PATH variable has no file but its record.
        part.file = paths.settings.display().to_string();
    }
    if record.path.enabled {
        match path_command(environment) {
            Ok(Some(path)) => part.file = path.display().to_string(),
            Ok(None) => {
                part.state = State::Missing;
                part.reason = Some(Reason::Absent);
            }
            Err(error) => {
                part.state = State::Error;
                part.error = Some(error);
            }
        }
    } else {
        let remains = match &paths.variable {
            Some(variable) => {
                crate::user_path_variable::remains(variable.as_ref(), &record.path.entries)
            }
            None => registration_remains(&paths, &record.path.profiles),
        };
        match remains {
            Ok(false) => {}
            Ok(true) => {
                part.state = State::Missing;
                part.reason = Some(Reason::Differs);
            }
            Err(error) => {
                part.state = State::Error;
                part.error = Some(error);
            }
        }
    }
    Ok(part)
}

pub(crate) fn path_command(environment: &Environment) -> Result<Option<PathBuf>, String> {
    let command = find_on_path(environment, "sok")?;
    if let Some(path) = &command
        && !is_sok(path)?
    {
        return Err(conflict(path));
    }
    Ok(command)
}

fn registration_remains(paths: &Paths, profiles: &[PathBuf]) -> Result<bool, String> {
    match link(&paths.public)? {
        Link::Target(target) if target == paths.private => return Ok(true),
        Link::Missing => match link(&paths.private)? {
            Link::Target(target) if is_sok(&target)? => return Ok(true),
            Link::Missing => {}
            _ => return Err(conflict(&paths.private)),
        },
        _ => {}
    }
    for file in profiles {
        if let Some(existing) = regular(file)?
            && owned_block(file, &existing.bytes)?.is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn disable(paths: &Paths, record: &mut Registration) -> Result<bool, String> {
    let mut changed = false;
    let mut failures = Vec::new();
    let links = (|| {
        let public = link(&paths.public)?;
        let owned = matches!(&public, Link::Target(target) if target == &paths.private);
        if owned {
            remove(&paths.public)?;
            changed = true;
        }
        if owned || matches!(public, Link::Missing) {
            match link(&paths.private)? {
                Link::Target(target) if is_sok(&target)? => {
                    remove(&paths.private)?;
                    changed = true;
                }
                Link::Missing => {}
                _ => return Err(conflict(&paths.private)),
            }
        }
        Ok(())
    })();
    if let Err(error) = links {
        failures.push(error);
    }
    let mut retained = Vec::new();
    for file in &record.path.profiles {
        match remove_block(file) {
            Ok(edited) => changed |= edited,
            Err(error) => {
                failures.push(error);
                retained.push(file.clone());
            }
        }
    }
    if retained != record.path.profiles {
        record.path.profiles = retained;
        match record.write(&paths.settings) {
            Ok(()) => changed = true,
            Err(error) => failures.push(error),
        }
    }
    if failures.is_empty() {
        Ok(changed)
    } else {
        Err(failures.join("\n"))
    }
}

fn enable(
    paths: &Paths,
    record: &mut Registration,
    environment: &Environment,
    shell: &str,
    executable: &Path,
) -> Result<bool, String> {
    if path_command(environment)?.is_some() {
        return Ok(false);
    }
    let system = platform::current()?;

    let public_missing = match link(&paths.public)? {
        Link::Missing => true,
        Link::Target(target) if target == paths.private => false,
        _ => return Err(conflict(&paths.public)),
    };
    let private = link(&paths.private)?;
    let target_is_ready = match &private {
        Link::Missing => false,
        Link::Target(target) if is_sok(target)? => match fs::metadata(target) {
            Ok(info) if system.executable(target, &info)? => {
                let resolved = dunce::canonicalize(target)
                    .map_err(|error| file_error(target.display(), &error))?;
                if !is_sok(&resolved)? {
                    return Err(conflict(&paths.private));
                }
                require_writable_volume(&resolved)?;
                true
            }
            Ok(_) => return Err(conflict(&paths.private)),
            Err(error) if error.kind() == ErrorKind::NotFound => false,
            Err(error) => return Err(file_error(target.display(), &error)),
        },
        _ => return Err(conflict(&paths.private)),
    };
    // default: an unset PATH has no folders to search before the user's bin folder.
    let path = environment.path.as_deref().unwrap_or("");
    let bin = parent(&paths.public)?;
    let in_path = std::env::split_paths(path).any(|entry| entry == bin);
    let profiles_to_edit = if in_path {
        None
    } else {
        Some(profiles(environment, &paths.home, shell)?)
    };

    let mut changed = false;
    if !target_is_ready {
        let target = dunce::canonicalize(executable)
            .map_err(|error| file_error(executable.display(), &error))?;
        let target = registered_sok(&target)?;
        let info = fs::metadata(&target).map_err(|error| file_error(target.display(), &error))?;
        if !system.executable(&target, &info)?
            || system.program_name(&target)?.as_deref() != Some("sok")
        {
            return Err(format!("{}: expected an executable sok", target.display()));
        }
        require_writable_volume(&target)?;
        directory(parent(&paths.private)?)?;
        match private {
            Link::Missing => system
                .create_symlink(&target, &paths.private)
                .map_err(|error| file_error(paths.private.display(), &error))?,
            // The private link is owned and serialized by the registration lock.
            _ => {
                let stage = TempDir::new_in(parent(&paths.private)?)
                    .map_err(|error| file_error(paths.private.display(), &error))?;
                let staged = stage.path().join("sok");
                let replaced = system
                    .create_symlink(&target, &staged)
                    .and_then(|()| fs::rename(&staged, &paths.private));
                let closed = stage.close();
                match (replaced, closed) {
                    (Ok(()), Ok(())) => {}
                    (Err(error), Ok(())) | (Ok(()), Err(error)) => {
                        return Err(file_error(paths.private.display(), &error));
                    }
                    (Err(error), Err(cleanup)) => {
                        return Err(format!(
                            "{}; cleanup {}",
                            file_error(paths.private.display(), &error),
                            file_error(paths.private.display(), &cleanup)
                        ));
                    }
                }
            }
        }
        changed = true;
    }

    if let Some(required) = profiles_to_edit {
        // Store potential ownership before editing, so removal can recover from a partial installation.
        let before = record.path.profiles.clone();
        for file in &required {
            if !record.path.profiles.contains(file) {
                record.path.profiles.push(file.clone());
            }
        }
        if before != record.path.profiles {
            record.write(&paths.settings)?;
            changed = true;
        }
        for file in &required {
            changed |= insert_block(file)?;
        }
        if record.path.profiles != required {
            for file in &record.path.profiles {
                if !required.contains(file) {
                    remove_block(file)?;
                }
            }
            record.path.profiles = required;
            record.write(&paths.settings)?;
            changed = true;
        }
    }
    if public_missing {
        directory(parent(&paths.public)?)?;
        system
            .create_symlink(&paths.private, &paths.public)
            .map_err(|error| file_error(paths.public.display(), &error))?;
        changed = true;
    }
    Ok(changed)
}

pub(crate) fn configure(
    environment: &Environment,
    shell: &str,
    executable: &Path,
    enabled: Option<bool>,
) -> Result<bool, String> {
    let system = platform::current()?;
    let paths = Paths::new(environment)?;
    // The links, the startup files and the record would belong to the user of the process, such as root under a sudo that keeps the
    // HOME of the person, and the person could no longer change them.
    if !system.owns_folder(&paths.home)? {
        return Err(format!(
            "{}: the home belongs to another user than this process",
            paths.home.display()
        ));
    }
    let (_, present) = Registration::read(&paths.settings)?;
    if !present && enabled.is_none() && path_command(environment)?.is_some() {
        return Ok(false);
    }
    let folder = parent(&paths.settings)?;
    directory(folder)?;
    let lock_path = folder.join("agent-setup.lock");
    let lock = system.open_agent_setup_lock_file(&lock_path)?;
    let result = (|| {
        let info = lock
            .metadata()
            .map_err(|error| file_error(lock_path.display(), &error))?;
        if !info.is_file() {
            return Err(conflict(&lock_path));
        }
        system.lock_file(&lock)?;
        let (mut record, present) = Registration::read(&paths.settings)?;
        let mut changed = false;
        if let Some(enabled) = enabled
            && (!present || enabled != record.path.enabled)
        {
            record.path.enabled = enabled;
            record.write(&paths.settings)?;
            changed = true;
        }
        if let Some(variable) = &paths.variable {
            changed |= if record.path.enabled {
                crate::user_path_variable::enable(
                    variable.as_ref(),
                    &paths,
                    &mut record,
                    environment,
                    executable,
                )?
            } else {
                crate::user_path_variable::disable(variable.as_ref(), &paths, &mut record)?
            };
        } else if record.path.enabled {
            changed |= enable(&paths, &mut record, environment, shell, executable)?;
        } else {
            changed |= disable(&paths, &mut record)?;
        }
        Ok(changed)
    })();
    match (result, system.close_file(lock, &lock_path)) {
        (result, Ok(())) => result,
        (Ok(_), Err(error)) => Err(error),
        (Err(error), Err(close)) => Err(format!("{error}; close {close}")),
    }
}
