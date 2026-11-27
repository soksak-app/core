//! The save place of a new document (docs/spec/plugins.md#pluginjson): the host shows the save panel in the project root of
//! the window and answers the chosen file relative to that root.

use std::path::{Component, Path};
use std::sync::PoisonError;

use crate::framework::Window;
use serde::{Deserialize, Serialize};

use crate::windows::window_data;

/// The argument of the filePlace call: the file name that the save panel offers.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilePlaceRequest {
    pub name: String,
}

/// The answer of filePlace: the chosen file relative to the project root, or `None` when the person cancelled.
#[derive(Serialize)]
pub struct FilePlaced {
    pub path: Option<String>,
}

/// Refuses a name that is not a file name: empty, `.`, `..`, or holding a separator.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
        return Err(format!("file place: name {name} is not a file name"));
    }
    Ok(())
}

/// Answers `chosen` relative to `root` with `/` between its parts, after the symbolic links of `root` and of the folder of
/// `chosen` are resolved, and refuses a place that is not inside `root`.
pub fn relative(root: &Path, chosen: &Path) -> Result<String, String> {
    let outside = || {
        format!(
            "file place: {} is outside the project {}",
            chosen.display(),
            root.display()
        )
    };
    let real_root = root
        .canonicalize()
        .map_err(|error| format!("file place: {}: {error}", root.display()))?;
    // default: a place without a parent folder or a file name is the root of the file system, which no project holds.
    let (Some(parent), Some(name)) = (chosen.parent(), chosen.file_name()) else {
        return Err(outside());
    };
    let folder = parent
        .canonicalize()
        .map_err(|error| format!("file place: {}: {error}", chosen.display()))?;
    let resolved = folder.join(name);
    let inside = resolved.strip_prefix(&real_root).map_err(|_| outside())?;
    let parts: Vec<String> = inside
        .components()
        .map(|component| match component {
            Component::Normal(part) => Ok(part.to_string_lossy().into_owned()),
            _ => Err(outside()),
        })
        .collect::<Result<_, _>>()?;
    if parts.is_empty() {
        return Err(outside());
    }
    Ok(parts.join("/"))
}

/// The page's filePlace call: shows the save panel of the window in its project root with the name and answers the chosen
/// file relative to that root.
pub fn place(window: &Window, request: FilePlaceRequest) -> Result<FilePlaced, String> {
    check_name(&request.name)?;
    let context = window_data(window)?;
    let root = context
        .root
        .lock()
        // default: a lock that a panicking thread poisoned still holds the root of the window, which is only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if root.is_empty() {
        return Err("file place: the window shows no project".to_string());
    }
    let chosen = crate::dialog::save_path(window, &request.name, Some(Path::new(&root)))
        .map_err(|error| format!("file place: save panel: {error}"))?;
    let Some(chosen) = chosen else {
        return Ok(FilePlaced { path: None });
    };
    Ok(FilePlaced {
        path: Some(relative(Path::new(&root), &chosen)?),
    })
}

/// The argument of the folderSave call: the name of the new folder that the save panel offers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FolderSaveRequest {
    pub suggested_name: String,
}

/// Refuses a suggested name that is not one path element: empty, `.`, `..`, or holding a separator or a NUL character.
pub fn check_folder_save_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', '\0']) {
        return Err(format!("folder save: name {name} is not a file name"));
    }
    Ok(())
}

/// The page's folderSave call: shows the save panel of the window with the suggested name and answers the absolute path that
/// the person chose, or `None` when the person cancelled. It creates nothing.
pub fn folder_save(window: &Window, request: FolderSaveRequest) -> Result<Option<String>, String> {
    check_folder_save_name(&request.suggested_name)?;
    let chosen = crate::dialog::save_path(window, &request.suggested_name, None)
        .map_err(|error| format!("folder save: save panel: {error}"))?;
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    if !chosen.is_absolute() {
        return Err(format!(
            "folder save: the save panel answered {}, which is not an absolute path",
            chosen.display()
        ));
    }
    Ok(Some(chosen.display().to_string()))
}
