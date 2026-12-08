//! The folder and the save panels of Windows: the file dialogs of the system, `IFileOpenDialog` with `FOS_PICKFOLDERS` and
//! `IFileSaveDialog`, owned by the window, which they disable while they show. A dialog runs a modal message loop until it
//! closes. On the main thread that loop would dispatch the messages of GPUI while the host work that asked for the panel holds
//! the application context of GPUI, whose second borrow panics, so a panel runs on a thread of its own, a single-threaded
//! apartment as the dialogs require, while the main thread keeps its message loop, as GPUI shows its own dialogs
//! (`show_dialog` in `dialog.rs` of gpui-pre-windows 0.3.15). `show_folder` and `show_save`, the panels of the platform
//! interface, return at once and give the answer to its receiver on the main thread; `choose_folder` and `save_file` wait for
//! the panel on the calling thread, which is therefore not the main thread. rfd, the dialog library of the dialog plugin of Tauri, answers every failure of a dialog as
//! a cancel, and the panels return each failure, so they call the dialogs here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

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

use super::PanelAnswer;

/// The answer of a folder or a save panel: the chosen path, None for a cancel, or the error of the panel.
type Answer = Result<Option<PathBuf>, String>;

/// Shows the folder panel with title, owned by window, and returns the chosen folder, or None for a cancel. The window tests
/// call it; the platform interface shows the panel with `show_folder`.
#[cfg(feature = "test-seam")]
pub fn choose_folder(window: *mut c_void, title: &str) -> Answer {
    on_panel_thread(window, "folder panel", folder_panel(title))
}

/// Shows the folder panel with title, owned by window, and returns at once; answer receives the chosen folder, or None for a
/// cancel, on the main thread.
pub fn show_folder(window: *mut c_void, title: &str, answer: PanelAnswer) {
    answer_later(window, "folder panel", folder_panel(title), answer);
}

/// The dialog of the folder panel with title.
fn folder_panel(
    title: &str,
) -> impl FnOnce(HWND) -> ::windows::core::Result<Option<PathBuf>> + Send + 'static {
    let title = HSTRING::from(title);
    move |owner| {
        // SAFETY: the thread is a single-threaded apartment, and the dialog lives until the function returns.
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(&title)?;
            chosen(&dialog, owner)
        }
    }
}

/// Shows the save panel with the name name, in directory when it is given, owned by window, and returns the chosen path, or
/// None for a cancel. A directory that the shell cannot name is an error. The window tests call it; the platform interface shows
/// the panel with `show_save`.
#[cfg(feature = "test-seam")]
pub fn save_file(window: *mut c_void, name: &str, directory: Option<PathBuf>) -> Answer {
    on_panel_thread(window, "save panel", save_panel(name, directory))
}

/// Shows the save panel with the name name, in directory when it is given, owned by window, and returns at once; answer receives
/// the chosen path, or None for a cancel, on the main thread.
pub fn show_save(window: *mut c_void, name: &str, directory: Option<PathBuf>, answer: PanelAnswer) {
    answer_later(window, "save panel", save_panel(name, directory), answer);
}

/// The dialog of the save panel with the name name, in directory when it is given.
fn save_panel(
    name: &str,
    directory: Option<PathBuf>,
) -> impl FnOnce(HWND) -> ::windows::core::Result<Option<PathBuf>> + Send + 'static {
    let name = HSTRING::from(name);
    move |owner| {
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
    }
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
#[cfg(feature = "test-seam")]
fn on_panel_thread(
    window: *mut c_void,
    what: &'static str,
    panel: impl FnOnce(HWND) -> ::windows::core::Result<Option<PathBuf>> + Send + 'static,
) -> Answer {
    if crate::service::is_main_thread() {
        return Err(format!(
            "{what}: the panel is asked on the main thread, whose message loop runs while the panel shows"
        ));
    }
    let owner = window as usize;
    soksak_host::routine::spawn_named(what, move || run_panel(owner, what, panel))
        .join()
        .map_err(|_| format!("{what}: the thread of the panel ended with a panic"))?
}

thread_local! {
    /// The receivers of the panels that `answer_later` showed, by the number of the panel, until each panel answers. They live on
    /// the main thread, where each receiver runs.
    static WAITING: RefCell<HashMap<u64, PanelAnswer>> = RefCell::new(HashMap::new());
}

/// The number of the next panel of `answer_later`.
static NEXT_PANEL: AtomicU64 = AtomicU64::new(1);

/// Runs panel on a thread of its own, a single-threaded apartment, with the window as the owner of its dialog, and returns at once;
/// answer receives its answer on the main thread, where this runs. what names the panel in each error.
fn answer_later(
    window: *mut c_void,
    what: &'static str,
    panel: impl FnOnce(HWND) -> ::windows::core::Result<Option<PathBuf>> + Send + 'static,
    answer: PanelAnswer,
) {
    let number = NEXT_PANEL.fetch_add(1, Ordering::Relaxed);
    WAITING.with(|waiting| waiting.borrow_mut().insert(number, answer));
    let owner = window as usize;
    soksak_host::routine::spawn_named(what, move || {
        let answered = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_panel(owner, what, panel)
        })) {
            Ok(answered) => answered,
            Err(_) => Err(format!(
                "{what}: the thread of the panel ended with a panic"
            )),
        };
        let posted = crate::service::post_step(Box::new(move || {
            // default: a receiver that is gone belongs to an application that ended, which waits for no answer.
            if let Some(answer) = WAITING.with(|waiting| waiting.borrow_mut().remove(&number)) {
                answer(answered);
            }
        }));
        if let Err(error) = posted {
            soksak_host::application_log::log_error(what, error);
        }
    });
}

/// Runs panel on the calling thread, which is not the main thread, as a single-threaded apartment, with the window owner as the
/// owner of its dialog, and returns its answer. what names the panel in each error.
fn run_panel(
    owner: usize,
    what: &'static str,
    panel: impl FnOnce(HWND) -> ::windows::core::Result<Option<PathBuf>>,
) -> Answer {
    // SAFETY: IsWindow accepts any value and answers whether it names a window.
    if !unsafe { IsWindow(Some(HWND(owner as *mut c_void))) }.as_bool() {
        return Err(format!("{what}: the window is closed"));
    }
    // SAFETY: the thread starts COM once, as a single-threaded apartment, and ends it after the panel.
    let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if started.is_err() {
        return Err(format!(
            "{what}: COM does not start: {}",
            ::windows::core::Error::from(started)
        ));
    }
    let answer = panel(HWND(owner as *mut c_void)).map_err(|error| format!("{what}: {error}"));
    // SAFETY: the thread started COM above, and every object of the panel was released when it returned.
    unsafe { CoUninitialize() };
    answer
}
