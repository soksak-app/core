//! The output of the commands: the platform key on which sok runs, the replacement of a file in one step, and JSON results.

use std::fs::Permissions;
use std::io::Write;
use std::path::Path;

use serde_json::Value;

use crate::platform;

/// The platform key on which sok runs.
pub fn current_platform() -> Result<String, String> {
    platform::current()?.key()
}

/// Writes to a new file of the platform beside path and renames it to change path once; each failure names path. When a step
/// fails, it removes the new file.
fn replace_with(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> Result<(), String>,
) -> Result<(), String> {
    let platform = platform::current()?;
    let (mut file, temp) = platform.create_replacement_file(path)?;
    let written = write(&mut file).and_then(|()| {
        file.sync_all()
            .map_err(|error| crate::files::file_error(path.display(), &error))
    });
    let closed = platform.close_file(file, path);
    let result = match (written, closed) {
        (Err(error), Err(close)) => Err(format!("{error}; close {close}")),
        (Err(error), Ok(())) => Err(error),
        (Ok(()), closed) => closed,
    }
    .and_then(|()| {
        platform
            .replace_file(&temp, path)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    });
    result.map_err(|error| {
        crate::files::with_cleanup(error, &temp, |path| std::fs::remove_file(path))
    })
}

/// Changes path once with data.
pub fn replace_file(path: &Path, data: &[u8]) -> Result<(), String> {
    replace_with(path, |file| {
        file.write_all(data)
            .map_err(|error| crate::files::file_error(path.display(), &error))
    })
}

/// Changes path once with data and gives the file mode, such as the mode of the file that it replaces.
pub fn replace_file_mode(path: &Path, data: &[u8], mode: Permissions) -> Result<(), String> {
    replace_with(path, |file| {
        file.write_all(data)
            .and_then(|()| file.set_permissions(mode))
            .map_err(|error| crate::files::file_error(path.display(), &error))
    })
}

/// Writes bytes as lowercase hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Reads one JSON file of the folder.
pub fn read_json_file(dir: &Path, name: &str) -> Result<Value, String> {
    let path = dir.join(name);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| crate::files::file_error(path.display(), &error))?;
    serde_json::from_str(&text)
        .map_err(|error| format!("{} is not valid JSON: {error}", path.display()))
}

/// Writes the result with two-space indentation.
pub fn print_json<T: serde::Serialize + ?Sized>(
    stdout: &mut dyn Write,
    value: &T,
) -> Result<(), String> {
    let text =
        crate::json_write::write_json_pretty_string(value).map_err(|error| error.to_string())?;
    writeln!(stdout, "{text}").map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "output_test.rs"]
mod tests;
