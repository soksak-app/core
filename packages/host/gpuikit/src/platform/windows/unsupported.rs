//! The operations of the platform interface that the Windows implementation of the GPUI framework adapter does not implement.
//! Every function returns a "not implemented on windows" error.

use std::ffi::c_void;
use std::path::PathBuf;

use soksak_host::framework::AppHandle;
use soksak_host::menu::Menu;

/// Returns an error that names operation.
fn missing<T>(operation: &str) -> Result<T, String> {
    Err(format!("{operation} is not implemented on windows"))
}

pub fn set_menu(_app: &AppHandle, _menus: Vec<Menu>) -> Result<(), String> {
    missing("application menu")
}

pub fn register_deep_links(_app: AppHandle) -> Result<(), String> {
    missing("deep links")
}

pub fn choose_folder(_window: *mut c_void, _title: &str) -> Result<Option<PathBuf>, String> {
    missing("folder panel")
}

pub fn save_file(
    _window: *mut c_void,
    _name: &str,
    _directory: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    missing("save panel")
}
