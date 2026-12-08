//! The location of the application folder that the person keeps (docs/spec/installation.md#application-update). Windows has
//! no App Translocation, so the original path of an application folder is the folder itself, as on Linux.

use std::path::{Path, PathBuf};

/// Returns the application folder at path, which is the folder that the person keeps. A folder whose status cannot be read
/// is the error `stat <path>: <reason>`.
pub fn original_path(path: &Path) -> Result<PathBuf, String> {
    std::fs::metadata(path).map_err(|error| format!("stat {}: {error}", path.display()))?;
    Ok(path.to_path_buf())
}
