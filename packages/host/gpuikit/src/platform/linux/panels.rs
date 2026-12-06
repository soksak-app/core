//! The folder panel and the save panel of the Linux implementation, which the shared native library shows modal and transient
//! for the X window of the GPUI window (`file_panel.h`).
//!
//! The file chooser of GPUI on Linux (`prompt_for_paths` and `prompt_for_new_path` of gpui-pre-linux 0.3.15) asks only the file
//! chooser portal, with a fixed title, for the window that holds the keyboard, and fails where no portal runs, so it misses the
//! title of the folder panel and the window of the request (docs/spec/hosts.md#dialog-parent).

use std::ffi::{CStr, CString, OsString, c_char, c_void};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use super::super::PanelAnswer;
use super::foreign_top::owned_text;

type Answered = extern "C" fn(context: *mut c_void, path: *const c_char, error: *const c_char);

unsafe extern "C" {
    fn main_sp_file_panel_choose_folder(
        top: u32,
        title: *const c_char,
        answered: Answered,
        context: *mut c_void,
        error: *mut *mut c_char,
    ) -> bool;
    fn main_sp_file_panel_save(
        top: u32,
        name: *const c_char,
        directory: *const c_char,
        answered: Answered,
        context: *mut c_void,
        error: *mut *mut c_char,
    ) -> bool;
}

/// The answer of a panel, which the native library calls once on the worker with the context that `show` boxed.
extern "C" fn answered(context: *mut c_void, path: *const c_char, error: *const c_char) {
    // SAFETY: context is the box that `show` leaked for this panel, and the library calls the answer once.
    let answer = unsafe { Box::from_raw(context.cast::<PanelAnswer>()) };
    let chosen = if !error.is_null() {
        // SAFETY: the library lends a NUL-terminated text for the call.
        let error = unsafe { CStr::from_ptr(error) };
        // default: an error text that is not UTF-8 is reported with its bytes, so the error of the panel still reaches the caller.
        Err(error.to_str().map(str::to_owned).unwrap_or_else(|_| {
            format!("the panel gave an error text that is not UTF-8: {error:?}")
        }))
    } else if path.is_null() {
        Ok(None)
    } else {
        // SAFETY: the library lends a NUL-terminated path for the call.
        let path = unsafe { CStr::from_ptr(path) };
        Ok(Some(PathBuf::from(OsString::from_vec(
            path.to_bytes().to_vec(),
        ))))
    };
    answer(chosen);
}

/// A text for the native library, or the error that names what holds a NUL character.
fn text(what: &str, value: &[u8]) -> Result<CString, String> {
    CString::new(value).map_err(|_| format!("the {what} holds a NUL character"))
}

/// Shows a panel through call, which receives the answer function and its context, and returns at once; the response of the
/// person gives answer the chosen path, or `None` when the person cancels. A refused panel gives answer the error of the library.
fn show(answer: PanelAnswer, call: impl FnOnce(Answered, *mut c_void, *mut *mut c_char) -> bool) {
    let context = Box::into_raw(Box::new(answer)).cast::<c_void>();
    let mut error = std::ptr::null_mut();
    if call(answered, context, &mut error) {
        // The dialog attached its sources to the main context outside a dispatch, so the next iteration queries them.
        super::main_context::wake();
        return;
    }
    // SAFETY: the library refused the panel and calls no answer, so the box returns here.
    let answer = unsafe { Box::from_raw(context.cast::<PanelAnswer>()) };
    answer(Err(if error.is_null() {
        "the native library refused the panel without an error text".to_owned()
    } else {
        owned_text(error)
    }));
}

/// Shows the folder panel with title for the GPUI window xid; the panel gives answer the chosen folder.
pub(super) fn choose_folder(xid: u32, title: &str, answer: PanelAnswer) {
    let title = match text("title of the folder panel", title.as_bytes()) {
        Ok(title) => title,
        Err(error) => return answer(Err(error)),
    };
    show(answer, |answered, context, error| {
        // SAFETY: the library copies the title before it returns.
        unsafe { main_sp_file_panel_choose_folder(xid, title.as_ptr(), answered, context, error) }
    });
}

/// Shows the save panel with name in directory for the GPUI window xid; the panel gives answer the chosen path. The panel asks
/// before it chooses an existing file, as the save panel of macOS does.
pub(super) fn save_file(xid: u32, name: &str, directory: Option<PathBuf>, answer: PanelAnswer) {
    let name = match text("name of the save panel", name.as_bytes()) {
        Ok(name) => name,
        Err(error) => return answer(Err(error)),
    };
    let directory = match directory
        .map(|directory| text("folder of the save panel", directory.as_os_str().as_bytes()))
        .transpose()
    {
        Ok(directory) => directory,
        Err(error) => return answer(Err(error)),
    };
    show(answer, |answered, context, error| {
        let directory = directory
            .as_ref()
            .map_or(std::ptr::null(), |directory| directory.as_ptr());
        // SAFETY: the library copies the name and reads the folder before it returns.
        unsafe { main_sp_file_panel_save(xid, name.as_ptr(), directory, answered, context, error) }
    });
}

#[cfg(test)]
#[path = "../../../tests/platform/linux/panels_test.rs"]
mod panels_test;
