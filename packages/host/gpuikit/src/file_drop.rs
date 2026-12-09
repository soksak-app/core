//! The files that a person drops on a window without a main page (docs/spec/native-surfaces.md#input-over-native-views). Such a
//! window has no main web view and so no file drop view of the shared native library, whose Linux implementation receives the drop on
//! the main web view. GPUI receives a drag of files from another application on its window, through XDND on X11, and delivers the
//! drop to the elements under the pointer as `ExternalPaths`. An element of the workbench that takes a drop of files takes it first;
//! the root of the window takes every other drop and gives the workbench `files-dropped` with the text that the file drop view writes,
//! as the mygo framework adapter does (`FileDropText` of `packages/host/mygo/src/frontend.go`).

use std::path::PathBuf;
use std::rc::Rc;

use gpui::InteractiveElement as _;
use gpui_kit as gpui;

/// The text of the event files-dropped: the JSON of {urls, x, y} that the file drop view writes on the hosts with a main page, with
/// the drop point x, y in window points from the top-left corner of the content of the window; the workbench parses it. The URL of a
/// folder ends with a slash, as that view writes it, and a path that no longer resolves refuses the drop as that view refuses it.
pub fn file_drop_text(paths: &[PathBuf], x: f64, y: f64) -> Result<String, String> {
    let mut urls = Vec::with_capacity(paths.len());
    for path in paths {
        let metadata = std::fs::metadata(path)
            .map_err(|error| format!("the drop was refused: {}: {error}", path.display()))?;
        let url = if metadata.is_dir() {
            url::Url::from_directory_path(path)
        } else {
            url::Url::from_file_path(path)
        }
        .map_err(|()| {
            format!(
                "the drop was refused: {} is no absolute path",
                path.display()
            )
        })?;
        urls.push(url.to_string());
    }
    let refused = |error: String| format!("the drop was refused: {error}");
    let (x, y) = (
        soksak_host::json_write::json_number("x", x).map_err(refused)?,
        soksak_host::json_write::json_number("y", y).map_err(refused)?,
    );
    soksak_host::json_write::write_json_string(&serde_json::json!({ "urls": urls, "x": x, "y": y }))
        .map_err(refused)
}

/// Makes element take each drop of files that no element inside it takes, and gives dropped the text of the drop
/// (`file_drop_text`) at the pointer position of the window. A drop that the text refuses is an error record of the place
/// `file drop`.
pub fn take_drops(element: gpui::Div, dropped: Rc<dyn Fn(String)>) -> gpui::Div {
    element.on_drop(move |paths: &gpui::ExternalPaths, window, _| {
        let position = window.mouse_position();
        match file_drop_text(paths.paths(), f64::from(position.x), f64::from(position.y)) {
            Ok(text) => dropped(text),
            Err(error) => soksak_host::application_log::log_error("file drop", error),
        }
    })
}

#[cfg(test)]
#[path = "../tests/file_drop/file_drop_test.rs"]
mod file_drop_test;
