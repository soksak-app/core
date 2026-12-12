//! The account homes of a plugin (docs/spec/plugins.md#account-homes): the folders `<shared root>/<plugin>/<id>`, which every
//! soksak application of the person uses and in which the account programs of the plugin keep the logins of a person, and the
//! move of the homes of an earlier version, `accounts/<id>` of the data folder of the plugin, into the shared root. The account runs
//! themselves run in the run table of program_run (docs/spec/native-surfaces.md#account-runs).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::event_log::Level;
use crate::event_record::emit_host;

/// The folder of the account homes of an earlier version in the data folder of a plugin, which `homes` moves into the shared root.
const ACCOUNT_HOMES: &str = "accounts";

/// The file of a home that names the kind of its account, so an add of another kind refuses the home.
const KIND_FILE: &str = ".soksak-account.json";

/// The environment variable that replaces the shared root of the account homes.
pub const ACCOUNTS_ROOT_VARIABLE: &str = "SOKSAK_ACCOUNTS_DIR";

/// A record of the plugin key accounts: the identifier and the kind of an account.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub kind: String,
}

/// The argument of accountHomes: the plugin and its records.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomesCall {
    pub plugin: String,
    pub accounts: Vec<Record>,
}

/// The argument of accountHomeCreate.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeCall {
    pub plugin: String,
    pub id: String,
    pub kind: String,
}

/// The content of the kind file of a home.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Kind {
    format: u64,
    kind: String,
}

/// What `homes` did with the home of an earlier version of a record: moved it into the shared root by rename or by copy, or kept
/// it because the shared root holds a home of the identifier.
#[derive(Debug, PartialEq)]
pub(crate) struct Move {
    pub id: String,
    pub from: PathBuf,
    pub home: PathBuf,
    pub result: &'static str,
}

/// The results of a [`Move`].
const RENAMED: &str = "rename";
const COPIED: &str = "copy";
const KEPT: &str = "kept";

/// The shared root of the account homes: the value of `SOKSAK_ACCOUNTS_DIR` when the process has it, and `soksak/accounts` of the
/// user data folder that data_dir answers otherwise (docs/spec/plugins.md#account-homes).
pub fn accounts_root(
    variable: Option<OsString>,
    data_dir: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<PathBuf, String> {
    match variable {
        Some(value) => {
            let root = PathBuf::from(&value);
            if !root.is_absolute() {
                return Err(format!(
                    "{ACCOUNTS_ROOT_VARIABLE} {} is not an absolute path",
                    value.to_string_lossy()
                ));
            }
            Ok(root.components().collect())
        }
        None => Ok(data_dir()?.join("soksak").join("accounts")),
    }
}

/// The shared root of the account homes of the application: `SOKSAK_ACCOUNTS_DIR` of the process, or the user data folder that the
/// framework names.
pub fn root_of(app: &crate::framework::AppHandle) -> Result<PathBuf, String> {
    accounts_root(std::env::var_os(ACCOUNTS_ROOT_VARIABLE), || {
        app.path().data_dir().map_err(|error| error.to_string())
    })
}

/// Whether the text has the form `[a-z][a-z0-9-]*`.
pub(crate) fn identifier(text: &str) -> bool {
    text.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether the text is an account identifier, which the person enters: 1 to 40 of `[a-z0-9_-]` (docs/spec/plugins.md#accounts).
fn account_identifier(text: &str) -> bool {
    (1..=40).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// The folder of the homes of plugin in the shared root, which this does not create.
pub(crate) fn homes_of(root: &Path, plugin: &str) -> Result<PathBuf, String> {
    if !identifier(plugin) {
        return Err(format!(
            "account home: plugin {plugin} is not a plugin identifier"
        ));
    }
    if !root.is_absolute() {
        return Err(format!(
            "{ACCOUNTS_ROOT_VARIABLE} {} is not an absolute path",
            root.display()
        ));
    }
    Ok(root.join(plugin))
}

/// Refuses an identifier and a kind outside their forms, so no path leaves the folder of the homes.
fn check_record(id: &str, kind: &str) -> Result<(), String> {
    if !account_identifier(id) {
        return Err(format!("account home {id} is not an account identifier"));
    }
    if !identifier(kind) {
        return Err(format!("account home: kind {kind} is not a kind"));
    }
    Ok(())
}

/// Moves the home of an earlier version of each record, `accounts/<id>` of the data folder of plugin in config, into the shared
/// root when the shared root holds no home of that identifier, writes host.account.home.moved or host.account.home.kept for each
/// such home, and answers `{folder}`, the folder of the homes of plugin in the shared root.
pub fn homes(
    root: &Path,
    config: &Path,
    plugin: &str,
    records: &[Record],
) -> Result<Value, String> {
    let (folder, moves) = move_homes(root, config, plugin, records);
    for item in moves.iter().flatten() {
        let mut fields = json!({
            "plugin": plugin,
            "id": item.id,
            "from": item.from.to_string_lossy(),
            "home": item.home.to_string_lossy(),
        });
        if item.result == KEPT {
            fields["reason"] = json!(
                "the shared root holds a home of this identifier, so the account uses it and the home of the data folder stays"
            );
            emit_host(Level::Warn, "host.account.home.kept", fields);
        } else {
            fields["move"] = json!(item.result);
            emit_host(Level::Info, "host.account.home.moved", fields);
        }
    }
    let folder = folder?;
    moves?;
    Ok(json!({ "folder": folder.to_string_lossy() }))
}

/// Moves the homes of an earlier version of records into the shared root, and answers the folder of the homes of plugin and what
/// it did with each home of an earlier version; a failure keeps the moves before it in the error.
pub(crate) fn move_homes(
    root: &Path,
    config: &Path,
    plugin: &str,
    records: &[Record],
) -> (Result<PathBuf, String>, Result<Vec<Move>, String>) {
    let folder = match homes_of(root, plugin) {
        Ok(folder) => folder,
        Err(error) => return (Err(error.clone()), Err(error)),
    };
    let checked = if !config.is_absolute() {
        Err(format!(
            "account home: configuration directory {} is not absolute",
            config.display()
        ))
    } else {
        records
            .iter()
            .try_for_each(|record| check_record(&record.id, &record.kind))
    };
    if let Err(error) = checked {
        return (Err(error.clone()), Err(error));
    }
    let earlier = config
        .join(crate::documents::PLUGIN_DATA)
        .join(plugin)
        .join(ACCOUNT_HOMES);
    let mut moves = Vec::new();
    for record in records {
        match move_home(&earlier.join(&record.id), &folder, record) {
            Ok(Some(item)) => moves.push(item),
            Ok(None) => {}
            Err(error) => {
                let error = format!("account home {}: {error}", record.id);
                // The moves before the failure happened, so their events are written with the failure.
                return (Err(error), Ok(moves));
            }
        }
    }
    (Ok(folder), Ok(moves))
}

/// Moves the home from of record into the folder of the homes when the folder holds no home of its identifier, and answers what it
/// did, or None when from does not exist.
fn move_home(from: &Path, folder: &Path, record: &Record) -> Result<Option<Move>, String> {
    match std::fs::symlink_metadata(from) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    }
    let home = folder.join(&record.id);
    let mut item = Move {
        id: record.id.clone(),
        from: from.to_path_buf(),
        home: home.clone(),
        result: RENAMED,
    };
    match std::fs::symlink_metadata(&home) {
        Ok(_) => {
            item.result = KEPT;
            return Ok(Some(item));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.to_string()),
    }
    let platform = crate::platform::current()?;
    platform.create_private_directories(folder)?;
    match std::fs::rename(from, &home) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::CrossesDevices => {
            // The shared root is on another volume, where no rename reaches, so the home is copied and its source removed after
            // the copy.
            item.result = COPIED;
            if let Err(error) = copy_home(from, &home) {
                return Err(match std::fs::remove_dir_all(&home) {
                    Ok(()) => error,
                    Err(removal) => format!("{error}; {}: {removal}", home.display()),
                });
            }
            std::fs::remove_dir_all(from).map_err(|error| error.to_string())?;
        }
        Err(error) => return Err(error.to_string()),
    }
    platform.set_file_mode(&home, 0o700)?;
    write_kind(&home, &record.kind)?;
    Ok(Some(item))
}

/// Copies the folder from to the new folder to: its folders with mode 0700, its regular files with their modes and its symbolic
/// links. The standard library copies one file and no folder, so the walk is written here.
pub(crate) fn copy_home(from: &Path, to: &Path) -> Result<(), String> {
    let platform = crate::platform::current()?;
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    std::fs::create_dir(to).map_err(|error| failed(to, error))?;
    platform.set_file_mode(to, 0o700)?;
    for entry in std::fs::read_dir(from).map_err(|error| failed(from, error))? {
        let entry = entry.map_err(|error| failed(from, error))?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().map_err(|error| failed(&source, error))?;
        if kind.is_dir() {
            copy_home(&source, &target)?;
        } else if kind.is_symlink() {
            let link = std::fs::read_link(&source).map_err(|error| failed(&source, error))?;
            platform.symbolic_link(&link, &target)?;
        } else if kind.is_file() {
            let mode = platform.file_mode(&source)?;
            std::fs::copy(&source, &target).map_err(|error| failed(&source, error))?;
            platform.set_file_mode(&target, mode)?;
        } else {
            return Err(format!(
                "{} is neither a folder, a regular file nor a symbolic link",
                source.display()
            ));
        }
    }
    Ok(())
}

/// Reads the kind file of home; a missing file answers None.
fn read_kind(home: &Path, id: &str) -> Result<Option<String>, String> {
    let text = match std::fs::read_to_string(home.join(KIND_FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("account home {id}: {error}")),
    };
    match serde_json::from_str::<Kind>(&text) {
        Ok(Kind { format: 1, kind }) if identifier(&kind) => Ok(Some(kind)),
        _ => Err(format!(
            "account home {id}: {KIND_FILE} is not {{format: 1, kind}}"
        )),
    }
}

/// Writes the kind file of home when home has none; a file that another writer wrote first stays.
fn write_kind(home: &Path, kind: &str) -> Result<(), String> {
    use std::io::Write;
    let mut data = serde_json::to_vec(&Kind {
        format: 1,
        kind: kind.to_string(),
    })
    .map_err(|error| error.to_string())?;
    data.push(b'\n');
    let path = home.join(KIND_FILE);
    match crate::platform::current()?.create_private_file(&path) {
        Ok(mut file) => file
            .write_all(&data)
            .map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// Creates the home of the account id of the kind with mode 0700 and the folders above it, or reuses the home of the same kind that
/// another application created (docs/spec/plugins.md#account-homes).
pub fn create(root: &Path, plugin: &str, id: &str, kind: &str) -> Result<(), String> {
    let home = homes_of(root, plugin)?.join(id);
    check_record(id, kind)?;
    let platform = crate::platform::current()?;
    platform
        .create_private_directories(&home)
        .map_err(|error| format!("account home {id}: {error}"))?;
    let held = match read_kind(&home, id)? {
        Some(held) => held,
        None => {
            let empty = std::fs::read_dir(&home)
                .map_err(|error| format!("account home {id}: {error}"))?
                .next()
                .is_none();
            if !empty {
                return Err(format!("the home of account {id} records no kind"));
            }
            write_kind(&home, kind).map_err(|error| format!("account home {id}: {error}"))?;
            // Another application may have written the kind file between the read and the write, so the file that stands decides.
            read_kind(&home, id)?.ok_or_else(|| {
                format!("account home {id}: {KIND_FILE} is missing after its write")
            })?
        }
    };
    if held != kind {
        return Err(format!(
            "the home of account {id} holds an account of kind {held}"
        ));
    }
    // A folder that existed keeps its mode through the creation, so the home takes 0700 also then.
    platform
        .set_file_mode(&home, 0o700)
        .map_err(|error| format!("account home {id}: {error}"))
}

#[cfg(test)]
#[path = "account_run_test.rs"]
mod account_run_test;
