//! The tab files of a view surface (docs/spec/native-surfaces.md#data-files): data files that live as long as the tab state of their
//! surface, in `tab-files/<surface name>/` of the configuration directory, which core removes on the paths that remove the entry of the
//! surface from `tab-state.json` (docs/spec/projects.md#persistence). The operations of the files of one surface and the removal and the
//! move of its folder hold the lock of its folder, so a folder is removed or moved after the operations of its files that started before
//! it.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use regex::Regex;
use serde_json::Value;

use crate::data_file::{append_file, file_name, lock_of, read_file, remove_file};

/// The forms of the ids of the surfaces that keep a tab state (docs/spec/native-surfaces.md#data-files): a tab id, a section surface id
/// `<space>/<sidebar>/<plugin>.<name>`, a tab overlay id `overlay/<tab>/<plugin>.<id>` and a modal id `dialog/<window>/<plugin>/@modal-<n>`.
static TAB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]*$").expect("tab id pattern"));
static SECTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([a-z0-9][a-z0-9-]*)/(left|right|top|bottom|[a-z0-9][a-z0-9-]*:(?:left|right|top|bottom))/[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$")
        .expect("section surface id pattern")
});
static OVERLAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^overlay/[a-z0-9][a-z0-9-]*/[a-z][a-z0-9-]*\.[a-z][a-z0-9-]*$")
        .expect("tab overlay id pattern")
});
static MODAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^dialog/[a-z0-9][a-z0-9-]*/[a-z][a-z0-9-]*/@modal-[1-9][0-9]*$")
        .expect("modal id pattern")
});

/// Tells whether surface has the form of the id of a surface with a tab state. No space has the id overlay, dialog or service, so a
/// section surface id never starts with them.
pub fn keeps_tab_state(surface: &str) -> bool {
    if TAB.is_match(surface) || OVERLAY.is_match(surface) || MODAL.is_match(surface) {
        return true;
    }
    SECTION
        .captures(surface)
        .is_some_and(|found| !matches!(&found[1], "overlay" | "dialog" | "service"))
}

/// The name of the folder of surface: the RFC 3986 percent-encoding of the id, which keeps the unreserved characters, as the name of a
/// tab session file.
fn folder_name(surface: &str) -> String {
    const NAME: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    utf8_percent_encode(surface, NAME).to_string()
}

/// The folder `tab-files/<surface name>` of surface.
fn folder_of(config: &Path, surface: &str) -> PathBuf {
    config.join("tab-files").join(folder_name(surface))
}

/// The path of the tab file name of surface; it refuses a surface without a tab state and a name that is not a file name.
pub(crate) fn file_of(config: &Path, surface: &str, name: &str) -> Result<PathBuf, String> {
    if !keeps_tab_state(surface) {
        return Err(format!(
            "data file {name}: surface {surface} keeps no tab state"
        ));
    }
    if !file_name(name) {
        return Err(format!("data file {name} is not a file name"));
    }
    Ok(folder_of(config, surface).join(name))
}

/// Runs work with the path of the tab file name of surface while it holds the lock of the folder of the surface.
fn held<T>(
    config: &Path,
    surface: &str,
    name: &str,
    work: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let path = file_of(config, surface, name)?;
    let lock = lock_of(path.parent().expect("a tab file has a folder"));
    // default: the lock guards no value, so a holder that stopped left nothing inconsistent, and that stop was already reported
    // as a panic report.
    let _held = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work(&path)
}

/// Appends text to the tab file name of surface and answers `{offset, size}`; the first append creates `tab-files/` and the folder of the
/// surface with mode 0700 and the file with mode 0600.
pub fn append(config: &Path, surface: &str, name: &str, text: &str) -> Result<Value, String> {
    held(config, surface, name, |path| append_file(path, name, text))
}

/// Reads the bytes from `from` up to `to` of the tab file name of surface and answers `{text, size}`; a file that does not exist has the
/// size 0.
pub fn read(config: &Path, surface: &str, name: &str, from: u64, to: u64) -> Result<Value, String> {
    held(config, surface, name, |path| {
        read_file(path, name, from, to)
    })
}

/// Removes the tab file name of surface; a file that does not exist changes nothing.
pub fn remove(config: &Path, surface: &str, name: &str) -> Result<(), String> {
    held(config, surface, name, |path| remove_file(path, name))
}

/// Lists the surfaces that have a folder in `tab-files/`, in name order, and `[]` without the folder; a folder whose name is not the
/// encoded name of the id of a surface with a tab state is refused.
pub fn list(config: &Path) -> Result<Value, String> {
    let entries = match std::fs::read_dir(config.join("tab-files")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Value::Array(vec![]));
        }
        Err(error) => return Err(error.to_string()),
    };
    let mut surfaces = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let surface = percent_decode_str(&name)
            .decode_utf8()
            .map(|id| id.into_owned())
            // default: a name that does not decode to UTF-8 is not the encoding of a surface id,
            // and the listing refuses its folder.
            .unwrap_or_default();
        if !directory || !keeps_tab_state(&surface) || folder_name(&surface) != name {
            return Err(format!(
                "tab-files/{name} does not name a surface with a tab state"
            ));
        }
        surfaces.push(surface);
    }
    surfaces.sort();
    Ok(Value::Array(
        surfaces.into_iter().map(Value::String).collect(),
    ))
}

/// Removes the folder of surface with its files after the operations of its files that started before it; a surface without a folder
/// changes nothing.
pub fn remove_folder(config: &Path, surface: &str) -> Result<(), String> {
    if surface.is_empty() {
        return Err("tab files remove requires a tab".into());
    }
    let folder = folder_of(config, surface);
    let lock = lock_of(&folder);
    // default: the lock guards no value, so a holder that stopped left nothing inconsistent, and that stop was already reported
    // as a panic report.
    let _held = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match std::fs::remove_dir_all(&folder) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("tab files of {surface}: {error}")),
    }
}

/// Moves the folder of surface to the folder of to, as `core.modal.place` moves the files of a modal to its new tab; a surface without a
/// folder changes nothing, and a to that has a folder is refused and changes nothing.
pub fn move_folder(config: &Path, surface: &str, to: &str) -> Result<(), String> {
    if surface.is_empty() || to.is_empty() {
        return Err("tab files move requires a tab and a to".into());
    }
    if !keeps_tab_state(to) {
        return Err(format!(
            "tab files of {surface}: surface {to} keeps no tab state"
        ));
    }
    let (from, target) = (folder_of(config, surface), folder_of(config, to));
    // The two locks are taken in the order of the paths, so two moves between the same folders never wait for each other.
    let (first, second) = match from <= target {
        true => (lock_of(&from), lock_of(&target)),
        false => (lock_of(&target), lock_of(&from)),
    };
    let _first = first
        .lock()
        // default: the locks guard no value, so a holder that stopped left nothing inconsistent, and that stop was already
        // reported as a panic report.
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _second = (from != target).then(|| {
        second
            .lock()
            // default: the second lock guards no value either, as the first lock.
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    });
    if !from.exists() {
        return Ok(());
    }
    if target.symlink_metadata().is_ok() {
        return Err(format!("tab files of {to} exist"));
    }
    std::fs::rename(&from, &target).map_err(|error| format!("tab files of {surface}: {error}"))
}

#[cfg(test)]
#[path = "tab_file_test.rs"]
mod tab_file_test;
