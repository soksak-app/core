//! The tab files of a view surface (docs/spec/native-surfaces.md#data-files): data files that live as long as the tab state of their
//! surface, in `tab-files/<surface name>/` of the configuration directory, which core removes on the paths that remove the entry of the
//! surface from `tab-state.json` (docs/spec/projects.md#persistence). F2043 Red: the functions name their form and refuse every call.

use std::path::Path;

use serde_json::Value;

/// Appends text to the tab file name of surface and answers `{offset, size}`.
pub fn append(config: &Path, surface: &str, name: &str, text: &str) -> Result<Value, String> {
    Err(format!(
        "tab file {name} of {surface} in {}: appending {} bytes is not implemented",
        config.display(),
        text.len()
    ))
}

/// Reads the bytes from `from` up to `to` of the tab file name of surface and answers `{text, size}`.
pub fn read(config: &Path, surface: &str, name: &str, from: u64, to: u64) -> Result<Value, String> {
    Err(format!(
        "tab file {name} of {surface} in {}: reading {from} to {to} is not implemented",
        config.display()
    ))
}

/// Removes the tab file name of surface; a file that does not exist changes nothing.
pub fn remove(config: &Path, surface: &str, name: &str) -> Result<(), String> {
    Err(format!(
        "tab file {name} of {surface} in {}: removing is not implemented",
        config.display()
    ))
}

#[cfg(test)]
#[path = "tab_file_test.rs"]
mod tab_file_test;
