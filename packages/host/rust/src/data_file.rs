//! The data files of a plugin (docs/spec/native-surfaces.md#data-files): append-only files in `files/` of the data folder of the plugin,
//! which a view appends to, reads a byte range of and removes through its view calls. The host runs the operations of one file one after
//! the other, so two appends never interleave and a read never sees a part of an append.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde::Deserialize;
use serde_json::{Value, json};

/// The longest range of a read: the bound of the kept output of a program run, since one reply carries no more than a run
/// (docs/spec/native-surfaces.md#program-runs).
pub const READ_LIMIT: u64 = crate::program_run::OUTPUT_LIMIT as u64;

/// The argument of dataFileAppend.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppendCall {
    pub surface: String,
    pub name: String,
    pub text: String,
}

/// The argument of dataFileRead.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadCall {
    pub surface: String,
    pub name: String,
    pub from: i64,
    pub to: i64,
}

/// The argument of dataFileRemove.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoveCall {
    pub surface: String,
    pub name: String,
}

/// Whether the text is the name of a data file, `^[a-z0-9][a-z0-9._-]{0,127}$`, so no name leaves the folder `files/`.
fn file_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 128
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes.iter().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

/// The path of the data file name of plugin.
fn file_of(config: &Path, plugin: &str, name: &str) -> Result<PathBuf, String> {
    if !crate::account_run::identifier(plugin) {
        return Err(format!(
            "data file: plugin {plugin} is not a plugin identifier"
        ));
    }
    if !file_name(name) {
        return Err(format!("data file {name} is not a file name"));
    }
    Ok(config
        .join("plugin-data")
        .join(plugin)
        .join("files")
        .join(name))
}

/// The lock of each data file path, which each operation of that file holds.
fn lock_of(path: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut locks = LOCKS
        .get_or_init(Default::default)
        .lock()
        // default: a thread that stopped while holding the lock changed the map only by one insert, so the map is consistent, and
        // that stop was already reported as a panic report.
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(locks.entry(path.to_path_buf()).or_default())
}

/// Appends text to the data file name of plugin, which it creates with mode 0600 in `files/` of mode 0700 at the first append, and
/// answers `{offset, size}`.
pub fn append(config: &Path, plugin: &str, name: &str, text: &str) -> Result<Value, String> {
    let path = file_of(config, plugin, name)?;
    let lock = lock_of(&path);
    // default: the lock guards no value, so a holder that stopped left nothing inconsistent, and that stop was already reported
    // as a panic report.
    let _held = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let failed = |error: String| format!("data file {name}: {error}");
    let platform = crate::platform::current().map_err(failed)?;
    let folder = path.parent().expect("a data file has a folder");
    platform
        .create_private_directories(folder)
        .map_err(failed)?;
    let mut file = platform.append_private_file(&path).map_err(failed)?;
    let offset = file
        .metadata()
        .map_err(|error| failed(error.to_string()))?
        .len();
    file.write_all(text.as_bytes())
        .map_err(|error| failed(error.to_string()))?;
    Ok(json!({"offset": offset, "size": offset + text.len() as u64}))
}

/// Reads the bytes from `from` up to `to` of the data file name of plugin and answers `{text, size}`; a file that does not exist has
/// the size 0.
pub fn read(config: &Path, plugin: &str, name: &str, from: u64, to: u64) -> Result<Value, String> {
    let path = file_of(config, plugin, name)?;
    let lock = lock_of(&path);
    // default: the lock guards no value, so a holder that stopped left nothing inconsistent, and that stop was already reported
    // as a panic report.
    let _held = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let failed = |error: std::io::Error| format!("data file {name}: {error}");
    let mut file = match std::fs::File::open(&path) {
        Ok(file) => Some(file),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(failed(error)),
    };
    let size = match &file {
        Some(file) => file.metadata().map_err(failed)?.len(),
        None => 0,
    };
    if from > to || to > size {
        return Err(format!(
            "data file {name}: range {from} to {to} is outside 0 to {size}"
        ));
    }
    if to - from > READ_LIMIT {
        return Err(format!(
            "data file {name}: range {from} to {to} is longer than {READ_LIMIT} bytes"
        ));
    }
    let Some(file) = file.as_mut().filter(|_| from < to) else {
        return Ok(json!({"text": "", "size": size}));
    };
    let mut bytes = vec![0; (to - from) as usize];
    file.seek(SeekFrom::Start(from)).map_err(failed)?;
    file.read_exact(&mut bytes).map_err(failed)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| format!("data file {name}: bytes {from} to {to} are not UTF-8"))?;
    Ok(json!({"text": text, "size": size}))
}

/// Removes the data file name of plugin after the operations of the file that started before it; a file that does not exist changes
/// nothing.
pub fn remove(config: &Path, plugin: &str, name: &str) -> Result<(), String> {
    let path = file_of(config, plugin, name)?;
    let lock = lock_of(&path);
    // default: the lock guards no value, so a holder that stopped left nothing inconsistent, and that stop was already reported
    // as a panic report.
    let _held = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("data file {name}: {error}")),
    }
}

/// The plugin of the view of surface, which owns the data files that the view names.
pub fn plugin_of(data: &crate::windows::WindowData, surface: &str) -> Result<String, String> {
    crate::documents::data_file_plugin(data, surface)
}

/// Answers a dataFileAppend of the page of the window.
pub fn append_call(
    data: &crate::windows::WindowData,
    config: &Path,
    call: AppendCall,
) -> Result<Value, String> {
    let plugin = plugin_of(data, &call.surface)?;
    append(config, &plugin, &call.name, &call.text)
}

/// Answers a dataFileRead of the page of the window; a negative offset is outside every file.
pub fn read_call(
    data: &crate::windows::WindowData,
    config: &Path,
    call: ReadCall,
) -> Result<Value, String> {
    let plugin = plugin_of(data, &call.surface)?;
    if call.from < 0 || call.to < 0 {
        let path = file_of(config, &plugin, &call.name)?;
        let size = match std::fs::metadata(&path) {
            Ok(meta) => meta.len(),
            // A file that does not exist has the size 0, as a read of it answers.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(error) => return Err(format!("data file {}: {error}", call.name)),
        };
        return Err(format!(
            "data file {}: range {} to {} is outside 0 to {size}",
            call.name, call.from, call.to
        ));
    }
    read(
        config,
        &plugin,
        &call.name,
        call.from as u64,
        call.to as u64,
    )
}

/// Answers a dataFileRemove of the page of the window.
pub fn remove_call(
    data: &crate::windows::WindowData,
    config: &Path,
    call: RemoveCall,
) -> Result<(), String> {
    let plugin = plugin_of(data, &call.surface)?;
    remove(config, &plugin, &call.name)
}

#[cfg(test)]
#[path = "data_file_test.rs"]
mod data_file_test;
