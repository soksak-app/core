//! The data files of a plugin (docs/spec/native-surfaces.md#data-files): append-only files in `files/` of the data folder of the plugin,
//! which a view appends to and reads a byte range of through its view calls. F2043 Red: the functions name their form and refuse every call.

use std::path::Path;

use serde_json::Value;

/// Appends text to the data file name of plugin and answers `{offset, size}`.
pub fn append(config: &Path, plugin: &str, name: &str, text: &str) -> Result<Value, String> {
    let _ = (config, plugin, name, text);
    Err("data file: not implemented".to_string())
}

/// Removes the data file name of plugin; a file that does not exist changes nothing.
pub fn remove(config: &Path, plugin: &str, name: &str) -> Result<(), String> {
    let _ = (config, plugin, name);
    Err("data file: not implemented".to_string())
}

/// Reads the bytes from `from` up to `to` of the data file name of plugin and answers `{text, size}`.
pub fn read(config: &Path, plugin: &str, name: &str, from: u64, to: u64) -> Result<Value, String> {
    let _ = (config, plugin, name, from, to);
    Err("data file: not implemented".to_string())
}

#[cfg(test)]
#[path = "data_file_test.rs"]
mod data_file_test;
