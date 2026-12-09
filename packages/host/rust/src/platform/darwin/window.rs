//! Window settings, window buttons and window numbers.

use std::ffi::{CStr, CString, c_char, c_void};

use crate::framework::Window;
use block2::{Block, RcBlock};
use serde_json::Value;

use super::super::{Frame, FullscreenResult, Handle, Hit};
use super::WindowFactsRead;

/// Returns the NSWindow address of the window.
pub fn handle(window: &Window) -> Result<Handle, String> {
    window
        .native_window()
        .map(|h| h as Handle)
        .map_err(|e| e.to_string())
}

pub fn set_main_webview(window: Handle, main: Handle) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_register_main_webview(
            window: *mut c_void,
            main: *mut c_void,
            failure: *mut *const c_char,
        ) -> *mut c_void;
    }
    let mut failure: *const c_char = std::ptr::null();
    if !unsafe {
        sp_window_register_main_webview(window as *mut c_void, main as *mut c_void, &mut failure)
    }
    .is_null()
    {
        return Ok(());
    }
    // The failure is a static text of the native library.
    let reason = unsafe { CStr::from_ptr(failure) }.to_string_lossy();
    Err(format!("the main web view was not registered: {reason}"))
}

pub fn show_window(window: Handle) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_show(window: *mut c_void);
    }
    unsafe { sp_window_show(window as *mut c_void) };
    Ok(())
}

pub fn place_new_window(window: Handle) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_place_new(window: *mut c_void, error: *mut *mut c_char) -> bool;
        fn free(pointer: *mut c_void);
    }
    let mut error = std::ptr::null_mut();
    if unsafe { sp_window_place_new(window as *mut c_void, &mut error) } {
        return Ok(());
    }
    let message = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error as *mut c_void) };
    Err(message)
}

pub fn reveal_after_load(window: Handle) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_reveal_after_load(window: *mut c_void, error: *mut *mut c_char) -> bool;
        fn free(pointer: *mut c_void);
    }
    let mut error = std::ptr::null_mut();
    if unsafe { sp_window_reveal_after_load(window as *mut c_void, &mut error) } {
        return Ok(());
    }
    let message = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error as *mut c_void) };
    Err(message)
}

/// Reads the current area of the window buttons without changing the placement.
pub fn controls(window: Handle) -> Frame {
    let mut rect = [0.0; 4];
    unsafe {
        unsafe extern "C" {
            fn windowControls(window: *mut c_void, out: *mut f64);
        }
        windowControls(window as *mut c_void, rect.as_mut_ptr());
    }
    (rect[0], rect[1], rect[2], rect[3])
}

/// Changes the window to full screen or back, and calls done once with the result of the change and its native message
/// (packages/native/src/platform/darwin/window_fullscreen.h).
pub fn fullscreen(
    window: Handle,
    on: bool,
    done: Box<dyn Fn(FullscreenResult, String)>,
) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_fullscreen(
            window: *mut c_void,
            on: bool,
            done: &Block<dyn Fn(i32, *const c_char)>,
        ) -> bool;
    }
    let done = RcBlock::new(move |result: i32, message: *const c_char| {
        let message = if message.is_null() {
            String::new()
        } else {
            // SAFETY: the message of a result is a static C string of the native side.
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        };
        let result = match result {
            0 => FullscreenResult::Done,
            1 => FullscreenResult::Refused,
            2 => FullscreenResult::Closed,
            _ => FullscreenResult::Failed,
        };
        done(result, message);
    });
    if unsafe { sp_window_fullscreen(window as *mut c_void, on, &done) } {
        Ok(())
    } else {
        Err("the window does not support full screen".into())
    }
}

/// The maximum frame rate of the screen that holds the window, or None when the window is on no screen.
pub fn refresh_rate(window: Handle) -> Result<Option<u64>, String> {
    unsafe extern "C" {
        fn sp_window_refresh_rate(window: *mut c_void) -> std::os::raw::c_long;
    }
    if window == 0 {
        return Err("window refresh rate: the window is gone".into());
    }
    // The native read answers 0 for a window on no screen and a positive rate otherwise.
    match unsafe { sp_window_refresh_rate(window as *mut c_void) } {
        0 => Ok(None),
        rate if rate > 0 => Ok(Some(rate as u64)),
        rate => Err(format!(
            "window refresh rate: the native read answered {rate}"
        )),
    }
}

/// Whether some part of the window is visible on screen (NSWindowOcclusionStateVisible).
pub fn on_screen(window: Handle) -> Result<bool, String> {
    unsafe extern "C" {
        fn sp_window_on_screen(window: *mut c_void) -> bool;
    }
    if window == 0 {
        return Err("window on screen: the window is gone".into());
    }
    Ok(unsafe { sp_window_on_screen(window as *mut c_void) })
}

/// Calls changed with whether the window is on screen whenever the occlusion state of the window changes (NSWindowDidChangeOcclusionStateNotification).
pub fn observe_occlusion(window: Handle, changed: Box<dyn Fn(bool)>) -> Result<(), String> {
    unsafe extern "C" {
        // The block takes the C bool of the library as u8 (native.rs).
        fn sp_window_observe_occlusion(window: *mut c_void, changed: &Block<dyn Fn(u8)>) -> bool;
    }
    let changed = RcBlock::new(move |on_screen: u8| changed(on_screen != 0));
    if unsafe { sp_window_observe_occlusion(window as *mut c_void, &changed) } {
        Ok(())
    } else {
        Err("the window occlusion cannot be observed without a window".into())
    }
}

/// Calls changed whenever the first responder of the window changes (key-value observing of firstResponder), and returns the
/// observation that end_responder_observation ends.
pub fn observe_responder(window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String> {
    unsafe extern "C" {
        fn sp_window_observe_responder(
            window: *mut c_void,
            changed: &Block<dyn Fn()>,
        ) -> *mut c_void;
    }
    let changed = RcBlock::new(changed);
    let observation = unsafe { sp_window_observe_responder(window as *mut c_void, &changed) };
    if observation.is_null() {
        Err("the first responder of the window cannot be observed".into())
    } else {
        Ok(observation as Handle)
    }
}

/// Ends the first responder observation that observe_responder returned. It does not use the window, so it may run after
/// AppKit released the window.
pub fn end_responder_observation(observation: Handle) {
    unsafe extern "C" {
        fn sp_window_end_responder_observation(observation: *mut c_void);
    }
    unsafe { sp_window_end_responder_observation(observation as *mut c_void) }
}

/// Calls changed whenever a sheet begins on the window or ends, after the begin attached the sheet, and returns the observation
/// that end_sheet_observation ends.
pub fn observe_sheet(window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String> {
    unsafe extern "C" {
        fn sp_window_observe_sheet(window: *mut c_void, changed: &Block<dyn Fn()>) -> *mut c_void;
    }
    let changed = RcBlock::new(changed);
    let observation = unsafe { sp_window_observe_sheet(window as *mut c_void, &changed) };
    if observation.is_null() {
        Err("the sheets of the window cannot be observed".into())
    } else {
        Ok(observation as Handle)
    }
}

/// Ends the sheet observation that observe_sheet returned. It does not use the window, so it may run after AppKit released the
/// window.
pub fn end_sheet_observation(observation: Handle) {
    unsafe extern "C" {
        fn sp_window_end_sheet_observation(observation: *mut c_void);
    }
    unsafe { sp_window_end_sheet_observation(observation as *mut c_void) }
}

/// Holds the dialogs of the pages of the window (webview_dialogs.h): each request goes to requested with its number and its
/// JSON, and release_dialogs ends the hold. It fails when the window holds its dialogs already.
pub fn hold_dialogs(window: Handle, requested: Box<dyn Fn(u64, String)>) -> Result<Handle, String> {
    unsafe extern "C" {
        fn sp_window_hold_dialogs(
            window: *mut c_void,
            requested: &Block<dyn Fn(u64, *const c_char)>,
        ) -> *mut c_void;
    }
    let requested = RcBlock::new(move |request: u64, json: *const c_char| {
        // The JSON is borrowed for the call.
        requested(
            request,
            unsafe { CStr::from_ptr(json) }
                .to_string_lossy()
                .into_owned(),
        )
    });
    let hold = unsafe { sp_window_hold_dialogs(window as *mut c_void, &requested) };
    if hold.is_null() {
        Err("the dialogs of the window are held already".into())
    } else {
        Ok(hold as Handle)
    }
}

/// Ends the hold of hold_dialogs: each of its requests that waits is answered as cancelled.
pub fn release_dialogs(hold: Handle) {
    unsafe extern "C" {
        fn sp_window_release_dialogs(hold: *mut c_void);
    }
    unsafe { sp_window_release_dialogs(hold as *mut c_void) }
}

/// Answers the request with paths, or cancels it; answered receives once whether the answer was applied, for a download
/// when the file was written.
pub fn answer_dialog(
    request: u64,
    paths: Vec<String>,
    cancel: bool,
    answered: Box<dyn FnOnce(Result<(), String>) + Send>,
) {
    unsafe extern "C" {
        fn sp_dialog_answer(
            request: u64,
            paths: *const *const c_char,
            count: usize,
            cancel: bool,
            answered: &Block<dyn Fn(*const c_char)>,
        );
    }
    let texts: Vec<CString> = match paths
        .iter()
        .map(|path| CString::new(path.as_str()))
        .collect::<Result<_, _>>()
    {
        Ok(texts) => texts,
        Err(_) => return answered(Err("a path holds a NUL byte".into())),
    };
    let pointers: Vec<*const c_char> = texts.iter().map(|text| text.as_ptr()).collect();
    // The native layer calls the block once; the cell hands answered to that call.
    let once = std::cell::Cell::new(Some(answered));
    let block = RcBlock::new(move |error: *const c_char| {
        let Some(answered) = once.take() else {
            return;
        };
        answered(if error.is_null() {
            Ok(())
        } else {
            Err(unsafe { CStr::from_ptr(error) }
                .to_string_lossy()
                .into_owned())
        })
    });
    unsafe { sp_dialog_answer(request, pointers.as_ptr(), pointers.len(), cancel, &block) }
}

/// Returns the title bar height of the window. It returns an error for a window that cannot have a title bar.
pub fn titlebar_height(window: Handle) -> Result<f64, String> {
    unsafe extern "C" {
        fn windowTitlebarHeight(window: *mut c_void) -> f64;
    }
    // 0 is the height of a window without a title bar (full screen), and a negative value means a window that cannot
    // get a title bar.
    let row = unsafe { windowTitlebarHeight(window as *mut c_void) };
    if row >= 0.0 {
        Ok(row)
    } else {
        Err("the window has no standard buttons or content view for a title bar".into())
    }
}

/// Creates the title bar of the window with height (pt). If it cannot be created, it returns the failure text of
/// native.
pub fn set_titlebar_height(window: Handle, height: f64) -> Result<(), String> {
    unsafe extern "C" {
        fn windowSetTitlebarHeight(
            window: *mut c_void,
            height: f64,
            failure: *mut *mut c_char,
        ) -> bool;
        fn free(pointer: *mut c_void);
    }
    let mut failure: *mut c_char = std::ptr::null_mut();
    if unsafe { windowSetTitlebarHeight(window as *mut c_void, height, &mut failure) } {
        return Ok(());
    }
    let message = unsafe { CStr::from_ptr(failure) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(failure as *mut c_void) };
    Err(message)
}

/// Returns the number that the window server assigned to this window and the windows attached to it, the window first
/// (windowNumbers of host_api_capture.h), as the Go host of macOS reads them.
///
/// The capture tool reads the composition result of the window server (page, surfaces, modals) by window number. It
/// does not bring the window to the front and does not take the focus from another window. A screen region capture
/// records the frontmost window, and bringing a window to the front changes the state under measurement. A handle without a
/// window has no number, which is an error.
#[cfg(feature = "diagnostics")]
pub fn numbers(window: Handle) -> Result<Vec<isize>, String> {
    unsafe extern "C" {
        fn windowNumbers(window: usize, out: *mut std::ffi::c_long, max: i32) -> i32;
    }
    // The library records at most the capacity, so a list that fills it is read again with a larger capacity until it ends
    // below the capacity.
    let mut capacity = 8;
    loop {
        let mut out: Vec<std::ffi::c_long> = vec![0; capacity];
        // SAFETY: window is the address of an NSWindow, and out holds capacity numbers.
        let count = unsafe { windowNumbers(window, out.as_mut_ptr(), capacity as i32) };
        let count = usize::try_from(count).map_err(|_| {
            format!("window numbers: the native library answered the count {count}")
        })?;
        if count == 0 {
            return Err("window numbers: the handle names no window".into());
        }
        if count < capacity {
            out.truncate(count);
            return Ok(out.into_iter().map(|number| number as isize).collect());
        }
        capacity *= 2;
    }
}

/// The view at window coordinates (x, y) from the top left of the content view (sp_window_hit of window_facts.h), as the Go host
/// of macOS reads it. The host looks for a web view in chain, so chain holds the web view that contains the point, which the
/// library answers as view, and is empty when no web view contains it; the leaf is the view that hitTest: of the content view
/// answers.
pub fn hit(window: Handle, x: f64, y: f64) -> Result<Hit, String> {
    unsafe extern "C" {
        fn main_sp_window_hit(window: usize, x: f64, y: f64) -> *mut c_char;
    }
    // SAFETY: window is the address of an NSWindow; the library checks it on the main thread.
    let text = unsafe { main_sp_window_hit(window, x, y) };
    if text.is_null() {
        return Err(
            "window hit testing: the native library read no facts and wrote the reason to the application log".into(),
        );
    }
    let facts = facts_value(text, "window hit testing")?;
    let malformed = || format!("window hit testing: the library answered {facts}");
    let view = facts
        .get("view")
        .and_then(Value::as_u64)
        .ok_or_else(malformed)?;
    let identifier = facts
        .get("identifier")
        .and_then(Value::as_str)
        .ok_or_else(malformed)?
        .to_string();
    let (view_class, view_frame) = match facts.get("hit") {
        Some(Value::Null) => (None, None),
        Some(leaf) => {
            let class = leaf
                .get("class")
                .and_then(Value::as_str)
                .ok_or_else(malformed)?;
            let frame = leaf.get("frame").ok_or_else(malformed)?;
            let number = |name: &str| {
                frame
                    .get(name)
                    .and_then(Value::as_f64)
                    .ok_or_else(malformed)
            };
            (
                Some(class.to_string()),
                Some((
                    number("x")?,
                    number("y")?,
                    number("width")?,
                    number("height")?,
                )),
            )
        }
        None => return Err(malformed()),
    };
    Ok(Hit {
        chain: if view == 0 {
            Vec::new()
        } else {
            vec![view as Handle]
        },
        identifier,
        view_class,
        view_frame,
    })
}

/// Reads and releases the JSON string that packages/native returned.
pub(super) fn facts_value(text: *mut c_char, what: &str) -> Result<Value, String> {
    unsafe extern "C" {
        fn sp_facts_free(text: *mut c_char);
    }
    if text.is_null() {
        return Err(format!("{what}: the window is gone"));
    }
    let parsed = serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes())
        .map_err(|e| format!("{what}: {e}"));
    unsafe { sp_facts_free(text) };
    parsed
}

unsafe extern "C" {
    fn sp_window_facts_finish(
        facts: *mut c_void,
        order_window: std::os::raw::c_long,
        error: *mut *mut c_char,
    ) -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// Takes the error text of a failed read of the facts, which the library allocated and the caller frees with free.
fn facts_error(error: *mut c_char) -> String {
    if error.is_null() {
        return "the native library reported a failure without its error text".into();
    }
    let message = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    message
}

/// The facts of the window but its order, read on the main thread.
pub fn facts_begin(window: Handle) -> Result<WindowFactsRead, String> {
    unsafe extern "C" {
        fn sp_window_composition(window: *mut c_void) -> *mut c_void;
        fn sp_window_facts_begin(
            window: *mut c_void,
            view: *mut c_void,
            order_window: *mut std::os::raw::c_long,
            error: *mut *mut c_char,
        ) -> *mut c_void;
    }
    let mut order: std::os::raw::c_long = 0;
    let mut error = std::ptr::null_mut();
    let read = unsafe {
        let window = window as *mut c_void;
        sp_window_facts_begin(
            window,
            sp_window_composition(window),
            &mut order,
            &mut error,
        )
    };
    if read.is_null() {
        return Err(format!("window state: {}", facts_error(error)));
    }
    Ok(WindowFactsRead {
        read: read as usize,
        order,
    })
}

/// The frame, the active state, the window buttons and the webviews of the window: the facts that facts_begin read with
/// the order of the window, which the window server answers on the calling thread.
pub fn facts_finish(mut read: WindowFactsRead) -> Result<Value, String> {
    let facts = std::mem::replace(&mut read.read, 0) as *mut c_void;
    let mut error = std::ptr::null_mut();
    let text =
        unsafe { sp_window_facts_finish(facts, read.order as std::os::raw::c_long, &mut error) };
    if text.is_null() {
        return Err(format!("window state: {}", facts_error(error)));
    }
    facts_value(text, "window state")
}

/// Releases the native facts of a read that was not finished. The order 0 asks the window server nothing.
pub fn release_facts(read: &mut WindowFactsRead) {
    let facts = std::mem::replace(&mut read.read, 0) as *mut c_void;
    if facts.is_null() {
        return;
    }
    unsafe extern "C" {
        fn sp_facts_free(text: *mut c_char);
    }
    let mut error = std::ptr::null_mut();
    let text = unsafe { sp_window_facts_finish(facts, 0, &mut error) };
    if !text.is_null() {
        unsafe { sp_facts_free(text) };
    }
    // The order 0 asks the window server nothing, so the release fails only through a defect of the library, which the text names.
    if !error.is_null() {
        crate::application_log::log_error("window facts release", facts_error(error));
    }
}

/// Reads the AppKit backing color space and ICC fingerprint for one diagnostic query.
#[cfg(feature = "diagnostics")]
pub fn color_space(window: Handle) -> Result<Value, String> {
    unsafe extern "C" {
        fn sp_window_color_space_facts(window: *mut c_void) -> *mut c_char;
    }
    facts_value(
        unsafe { sp_window_color_space_facts(window as *mut c_void) },
        "window color-space facts",
    )
}

/// Moves the upper left of the window frame to screen coordinates.
pub fn move_to(window: Handle, x: f64, y: f64) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_move(window: *mut c_void, x: f64, y: f64) -> bool;
    }
    if unsafe { sp_window_move(window as *mut c_void, x, y) } {
        Ok(())
    } else {
        Err("window placement: the window is gone".into())
    }
}

/// Orders the window in front of every window of its window level without activating the application.
pub fn raise(window: Handle) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_raise(window: *mut c_void) -> bool;
    }
    if unsafe { sp_window_raise(window as *mut c_void) } {
        Ok(())
    } else {
        Err("the window is gone or not ordered in".into())
    }
}

/// Orders the window behind every window of its window level without changing the active application.
pub fn lower(window: Handle) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_lower(window: *mut c_void) -> bool;
    }
    if unsafe { sp_window_lower(window as *mut c_void) } {
        Ok(())
    } else {
        Err("the window is gone or not ordered in".into())
    }
}

/// Minimizes the window with minimized true and restores it with false; a window already in that state stays as it is.
pub fn minimize(window: Handle, minimized: bool) -> Result<(), String> {
    unsafe extern "C" {
        fn sp_window_minimize(window: *mut c_void, minimized: bool) -> bool;
    }
    if unsafe { sp_window_minimize(window as *mut c_void, minimized) } {
        Ok(())
    } else {
        Err("the window is gone".into())
    }
}

/// The display list.
pub fn screens() -> Result<Value, String> {
    unsafe extern "C" {
        fn sp_screens() -> *mut c_char;
    }
    facts_value(unsafe { sp_screens() }, "display list")
}

/// Makes the window zoom and the animated size change finish within one screen update.
pub fn instant_resize() {
    unsafe extern "C" {
        fn windowResizeInstant();
    }
    unsafe { windowResizeInstant() }
}
