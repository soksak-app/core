//! The user PATH registration of a system that keeps the PATH of the user in a variable apart from the shells, the value Path of
//! HKCU\Environment on Windows (docs/spec/cli.md#user-path-registration): the folder of the registered sok is an entry of the
//! variable, the record lists the entries that the registration added, and no link or startup file is written.

use std::path::{Path, PathBuf};

use crate::files::file_error;
use crate::platform::{self, UserPathValue, UserPathVariable};
use crate::registration::registered_sok;
use crate::setup::{Environment, require_writable_volume};
use crate::user_path::{Paths, Registration, path_command};

/// The entries of the text of the variable; an empty text has none.
fn entries(variable: &dyn UserPathVariable, text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split(variable.separator()).map(String::from).collect()
}

/// Whether two entries name one folder, compared as the system compares names, without regard to case.
fn same_name(first: &str, second: &str) -> bool {
    first.to_lowercase() == second.to_lowercase()
}

/// Whether entry names one of the folders.
fn listed(entry: &str, folders: &[PathBuf]) -> bool {
    folders
        .iter()
        .any(|folder| same_name(&folder.to_string_lossy(), entry))
}

/// Whether the variable still holds an entry that the record lists.
pub(crate) fn remains(
    variable: &dyn UserPathVariable,
    listed_entries: &[PathBuf],
) -> Result<bool, String> {
    let Some(value) = variable.read()? else {
        return Ok(false);
    };
    Ok(entries(variable, &value.text)
        .iter()
        .any(|entry| listed(entry, listed_entries)))
}

/// Removes from the variable the entries that the record lists except keep, appends keep when it is no entry yet and keep is set,
/// and writes the value with its kind of expansion when it changed; an absent value is created as one that expands references.
fn rewrite(
    variable: &dyn UserPathVariable,
    listed_entries: &[PathBuf],
    keep: Option<&str>,
) -> Result<bool, String> {
    let read = variable.read()?;
    let present = read.is_some();
    let (text, expands) = match read {
        Some(value) => (value.text, value.expands),
        None => (String::new(), true),
    };
    let mut kept = Vec::new();
    let mut found = false;
    for entry in entries(variable, &text) {
        match keep {
            Some(keep) if same_name(&entry, keep) => {
                if !found {
                    kept.push(entry);
                }
                found = true;
            }
            _ if !listed(&entry, listed_entries) => kept.push(entry),
            _ => {}
        }
    }
    if let Some(keep) = keep
        && !found
    {
        kept.push(keep.to_string());
    }
    let rewritten = kept.join(&variable.separator().to_string());
    if (present && rewritten == text) || (!present && rewritten.is_empty()) {
        return Ok(false);
    }
    variable.write(&UserPathValue {
        text: rewritten,
        expands,
    })?;
    Ok(true)
}

/// Removes the listed entries from the variable and from the record.
pub(crate) fn disable(
    variable: &dyn UserPathVariable,
    paths: &Paths,
    record: &mut Registration,
) -> Result<bool, String> {
    let changed = rewrite(variable, &record.path.entries, None)?;
    if record.path.entries.is_empty() {
        return Ok(changed);
    }
    record.path.entries.clear();
    record.write(&paths.settings)?;
    Ok(true)
}

/// Appends the folder of the registered sok to the variable when no working sok is on the PATH of the environment, removes the
/// entries that the record lists for another folder, and lists the folder in the record.
pub(crate) fn enable(
    variable: &dyn UserPathVariable,
    paths: &Paths,
    record: &mut Registration,
    environment: &Environment,
    executable: &Path,
) -> Result<bool, String> {
    if path_command(environment)?.is_some() {
        return Ok(false);
    }
    let system = platform::current()?;
    let canonical = dunce::canonicalize(executable)
        .map_err(|error| file_error(executable.display(), &error))?;
    let canonical = registered_sok(&canonical)?;
    let info =
        std::fs::metadata(&canonical).map_err(|error| file_error(canonical.display(), &error))?;
    if !system.executable(&canonical, &info)?
        || system.program_name(&canonical)?.as_deref() != Some("sok")
    {
        return Err(format!(
            "{}: expected an executable sok",
            canonical.display()
        ));
    }
    require_writable_volume(&canonical)?;
    let folder = canonical
        .parent()
        .ok_or_else(|| format!("{} has no parent folder", canonical.display()))?
        .to_path_buf();
    let text = folder
        .to_str()
        .ok_or_else(|| format!("{} is not valid UTF-8", folder.display()))?
        .to_string();
    let mut changed = rewrite(variable, &record.path.entries, Some(&text))?;
    if record.path.entries != [folder.clone()] {
        record.path.entries = vec![folder];
        record.write(&paths.settings)?;
        changed = true;
    }
    Ok(changed)
}
