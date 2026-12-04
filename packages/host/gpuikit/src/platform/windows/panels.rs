//! The folder and the save panels of Windows: the file dialogs of the system, `IFileOpenDialog` with `FOS_PICKFOLDERS` and
//! `IFileSaveDialog`, owned by the window, which they disable while they show. A dialog runs a modal message loop until it
//! closes. On the main thread that loop would dispatch the messages of GPUI while the host work that asked for the panel holds
//! the application context of GPUI, whose second borrow panics, so a panel runs on a thread of its own, a single-threaded
//! apartment as the dialogs require, while the main thread keeps its message loop, as GPUI shows its own dialogs
//! (`show_dialog` in `dialog.rs` of gpui-pre-windows 0.3.15). The caller waits for the panel on its own thread, which is
//! therefore not the main thread. rfd, the dialog library of the dialog plugin of Tauri, answers every failure of a dialog as
//! a cancel, and the panels return each failure, so they call the dialogs here.

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt as _;
use std::path::PathBuf;

use ::windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use ::windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileDialog,
    IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use ::windows::Win32::UI::WindowsAndMessaging::IsWindow;
use ::windows::core::{HRESULT, HSTRING};

/// Shows the folder panel with title, owned by window, and returns the chosen folder, or None for a cancel.
pub fn choose_folder(window: *mut c_void, title: &str) -> Result<Option<PathBuf>, String> {
    let title = HSTRING::from(title);
    on_panel_thread(window, "folder panel", move |owner| {
        // SAFETY: the thread is a single-threaded apartment, and the dialog lives until the function returns.
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(&title)?;
            chosen(&dialog, owner)
        }
    })
}

/// Shows the save panel with the name name, in directory when it is given, owned by window, and returns the chosen path, or
/// None for a cancel. A directory that the shell cannot name is an error.
pub fn save_file(
    window: *mut c_void,
    name: &str,
    directory: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    let name = HSTRING::from(name);
    on_panel_thread(window, "save panel", move |owner| {
        // SAFETY: the thread is a single-threaded apartment, and the dialog and the folder live until the function returns.
        unsafe {
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM)?;
            dialog.SetFileName(&name)?;
            if let Some(directory) = directory {
                let folder: IShellItem =
                    SHCreateItemFromParsingName(&HSTRING::from(directory.as_os_str()), None)?;
                dialog.SetFolder(&folder)?;
            }
            chosen(&dialog, owner)
        }
    })
}

/// Shows dialog owned by owner and returns the file system path of its choice, or None for a cancel.
///
/// # Safety
///
/// The calling thread is the single-threaded apartment that created dialog.
unsafe fn chosen(dialog: &IFileDialog, owner: HWND) -> ::windows::core::Result<Option<PathBuf>> {
    // SAFETY: the caller holds the apartment of the dialog, and owner is a window.
    unsafe {
        if let Err(error) = dialog.Show(Some(owner)) {
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(error);
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        // The shell allocated the name, a string that ends with a null character, which is freed after the copy.
        let path = OsString::from_wide(name.as_wide());
        CoTaskMemFree(Some(name.0 as *const c_void));
        Ok(Some(PathBuf::from(path)))
    }
}

/// Runs panel on a thread of its own, a single-threaded apartment, with the window as the owner of its dialog, and returns its
/// answer. what names the panel in each error.
fn on_panel_thread(
    window: *mut c_void,
    what: &'static str,
    panel: impl FnOnce(HWND) -> ::windows::core::Result<Option<PathBuf>> + Send + 'static,
) -> Result<Option<PathBuf>, String> {
    if crate::service::is_main_thread() {
        return Err(format!(
            "{what}: the panel is asked on the main thread, whose message loop runs while the panel shows"
        ));
    }
    // SAFETY: IsWindow accepts any value and answers whether it names a window.
    if !unsafe { IsWindow(Some(HWND(window))) }.as_bool() {
        return Err(format!("{what}: the window is closed"));
    }
    let owner = window as usize;
    std::thread::Builder::new()
        .name(what.to_string())
        .spawn(move || {
            // SAFETY: the thread starts COM once, as a single-threaded apartment, and ends it after the panel.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .map_err(|error| format!("{what}: COM does not start: {error}"))?;
            let answer =
                panel(HWND(owner as *mut c_void)).map_err(|error| format!("{what}: {error}"));
            // SAFETY: the thread started COM above, and every object of the panel was released when it returned.
            unsafe { CoUninitialize() };
            answer
        })
        .map_err(|error| format!("{what}: the thread of the panel does not start: {error}"))?
        .join()
        .map_err(|_| format!("{what}: the thread of the panel ended with a panic"))?
}
