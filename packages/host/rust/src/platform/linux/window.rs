//! Window settings, window facts, window numbers and the dialogs of the pages of a window through the window functions of the
//! native library (host_api_window.h, host_api_webview.h, host_api_capture.h, window_facts.h). A window is the address of its
//! `GtkWindow`, which the framework adapter gives as the native window.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_ulonglong, c_void};
use std::sync::{Mutex, PoisonError};

use crate::framework::Window;
use serde_json::Value;

use super::super::{Frame, FullscreenResult, Handle, Hit};
use super::WindowFactsRead;

unsafe extern "C" {
    fn main_sp_window_register_main_webview(window: usize, main: *mut c_void) -> *mut c_char;
    fn main_sp_window_show(window: usize);
    fn main_sp_window_place_new(window: usize, error: *mut *mut c_char) -> bool;
    fn main_sp_window_reveal_after_load(window: usize, error: *mut *mut c_char) -> bool;
    fn main_windowResizeInstant();
    fn main_sp_window_facts_begin(
        window: usize,
        order: *mut c_long,
        error: *mut *mut c_char,
    ) -> *mut c_void;
    fn sp_window_facts_finish(
        facts: *mut c_void,
        order_window: c_long,
        error: *mut *mut c_char,
    ) -> *mut c_char;
    fn sp_facts_free(text: *mut c_char);
    fn main_sp_window_on_screen(window: usize) -> bool;
    #[cfg(feature = "diagnostics")]
    fn windowNumbers(window: usize, out: *mut c_long, max: i32) -> i32;
    fn main_windowTitlebarHeight(window: usize) -> f64;
    fn main_windowSetTitlebarHeight(window: usize, height: f64, failure: *mut *mut c_char) -> bool;
    fn main_windowControls(window: usize, out: *mut f64);
    fn main_sp_window_observe_occlusion(
        window: usize,
        changed: extern "C" fn(*mut c_void, bool),
        release: extern "C" fn(*mut c_void),
        context: *mut c_void,
    ) -> bool;
    fn nativeWindowFullscreen(window: usize, on: bool, callback: usize) -> bool;
    fn nativeWindowHoldDialogs(window: usize, callback: usize) -> *mut c_void;
    fn main_sp_window_release_dialogs(hold: *mut c_void);
    fn nativeDialogAnswer(
        request: c_ulonglong,
        paths: *mut *mut c_char,
        count: usize,
        cancel: bool,
        callback: usize,
    );
    fn main_sp_window_refresh_rate(window: usize) -> c_long;
    #[cfg(feature = "diagnostics")]
    fn main_sp_window_color_space_facts(window: usize) -> *mut c_char;
    fn main_sp_window_hit(window: usize, x: f64, y: f64) -> *mut c_char;
    fn main_sp_window_move(window: usize, x: f64, y: f64) -> bool;
    fn main_sp_window_raise(window: usize) -> bool;
    fn main_sp_window_lower(window: usize) -> bool;
    fn main_sp_window_minimize(window: usize, minimized: bool) -> bool;
    fn main_sp_screens() -> *mut c_char;
    fn free(pointer: *mut c_void);
}

/// Returns the GtkWindow address of the window.
pub fn handle(window: &Window) -> Result<Handle, String> {
    window
        .native_window()
        .map(|h| h as Handle)
        .map_err(|e| e.to_string())
}

/// Takes the text of the library, which the caller frees with free. A failure without a text is a defect of the library, which
/// the returned text names.
fn owned_text(text: *mut c_char) -> String {
    if text.is_null() {
        return "the native library reported a failure without its error text".into();
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc.
    let message = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    // SAFETY: the text was allocated by the library and is freed once.
    unsafe { free(text.cast()) };
    message
}

/// Registers main, the WebKitWebView that the framework shows the main page in, as the main web view of window. The library
/// refuses a web view that is missing or belongs to another window with that cause.
pub fn set_main_webview(window: Handle, main: Handle) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow and main the address that the framework gives as its web view.
    let failure = unsafe { main_sp_window_register_main_webview(window, main as *mut c_void) };
    if !failure.is_null() {
        return Err(format!(
            "the main web view was not registered: {}",
            owned_text(failure)
        ));
    }
    Ok(())
}

pub fn show_window(window: Handle) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow.
    unsafe { main_sp_window_show(window) };
    Ok(())
}

pub fn place_new_window(window: Handle) -> Result<(), String> {
    let mut error = std::ptr::null_mut();
    // SAFETY: window is the address of a GtkWindow, and error receives a text of the library on a failure.
    if unsafe { main_sp_window_place_new(window, &mut error) } {
        return Ok(());
    }
    Err(owned_text(error))
}

pub fn reveal_after_load(window: Handle) -> Result<(), String> {
    let mut error = std::ptr::null_mut();
    // SAFETY: window is the address of a GtkWindow, and error receives a text of the library on a failure.
    if unsafe { main_sp_window_reveal_after_load(window, &mut error) } {
        return Ok(());
    }
    Err(owned_text(error))
}

/// Makes the resize of a window take effect without an animation of the window frame.
pub fn instant_resize() -> Result<(), String> {
    // SAFETY: the function takes no arguments.
    unsafe { main_windowResizeInstant() };
    Ok(())
}

/// Reads and releases the JSON string that packages/native returned, or returns the reason of its failure, error.
fn facts_value(text: *mut c_char, error: *mut c_char, what: &str) -> Result<Value, String> {
    if text.is_null() {
        return Err(format!("{what}: {}", owned_text(error)));
    }
    // SAFETY: the library answers a NUL-terminated JSON text.
    let parsed = serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes())
        .map_err(|e| format!("{what}: {e}"));
    // SAFETY: the text was allocated by the library and is freed once.
    unsafe { sp_facts_free(text) };
    parsed
}

/// The facts of the window but its order, read on the main thread. The view that holds the surfaces is the child of the
/// GtkWindow (host_api_window.c).
pub fn facts_begin(window: Handle) -> Result<WindowFactsRead, String> {
    let mut order: c_long = 0;
    let mut error = std::ptr::null_mut();
    // SAFETY: window is the address of a GtkWindow, order receives the X window whose order the X server holds, and error
    // receives a text of the library on a failure.
    let read = unsafe { main_sp_window_facts_begin(window, &mut order, &mut error) };
    if read.is_null() {
        return Err(format!("window state: {}", owned_text(error)));
    }
    Ok(WindowFactsRead {
        read: read as usize,
        order,
    })
}

/// The frame, the active state, the window buttons and the webviews of the window: the facts that facts_begin read with the
/// order of the window, which the X server answers on the calling thread.
pub fn facts_finish(mut read: WindowFactsRead) -> Result<Value, String> {
    let facts = std::mem::replace(&mut read.read, 0) as *mut c_void;
    let mut error = std::ptr::null_mut();
    // SAFETY: facts is the result of facts_begin, which this call takes, and error receives a text of the library on a failure.
    let text = unsafe { sp_window_facts_finish(facts, read.order as c_long, &mut error) };
    facts_value(text, error, "window state")
}

/// Releases the native facts of a read that was not finished. The order 0 asks the X server nothing.
pub fn release_facts(read: &mut WindowFactsRead) {
    let facts = std::mem::replace(&mut read.read, 0) as *mut c_void;
    if facts.is_null() {
        return;
    }
    let mut error = std::ptr::null_mut();
    // SAFETY: facts is the result of facts_begin, which this call takes, and error receives a text of the library on a failure.
    let text = unsafe { sp_window_facts_finish(facts, 0, &mut error) };
    if !text.is_null() {
        // SAFETY: the text was allocated by the library and is freed once.
        unsafe { sp_facts_free(text) };
    }
    // The order 0 reads nothing of the X server, so the release fails only through a defect of the library, which the text names.
    if !error.is_null() {
        crate::application_log::log_error("window facts release", owned_text(error));
    }
}

/// Whether some part of the window is visible on screen: mapped, viewable, neither iconified nor withdrawn, and not covered by
/// the windows that the X server stacks above it (window_facts.c).
pub fn on_screen(window: Handle) -> Result<bool, String> {
    if window == 0 {
        return Err("window on screen: the window is gone".into());
    }
    // SAFETY: window is the address of a GtkWindow.
    Ok(unsafe { main_sp_window_on_screen(window) })
}

/// Returns the X window number of the window and of the windows that are transient for it, the window first. The capture tool
/// names a window by this number and reads the page, surfaces and dialogs that the X server holds without moving the window to
/// the front. A window that GTK has not realized has no number, which is an error.
#[cfg(feature = "diagnostics")]
pub fn numbers(window: Handle) -> Result<Vec<isize>, String> {
    // The library records at most the capacity, so a list that fills it is read again with a larger capacity until it ends
    // below the capacity.
    let mut capacity = 8;
    loop {
        let mut out: Vec<c_long> = vec![0; capacity];
        // SAFETY: window is the address of a GtkWindow, and out holds capacity numbers.
        let count = unsafe { windowNumbers(window, out.as_mut_ptr(), capacity as i32) };
        let count = usize::try_from(count).map_err(|_| {
            format!("window numbers: the native library answered the count {count}")
        })?;
        if count == 0 {
            return Err(
                "window numbers: the window has no X window, because GTK has not realized it"
                    .into(),
            );
        }
        if count < capacity {
            out.truncate(count);
            return Ok(out.into_iter().map(|number| number as isize).collect());
        }
        capacity *= 2;
    }
}

/// Returns the title bar height (pt) in the content of the window, which is 0 on Linux: the window manager draws the title bar
/// outside the content (packages/native/src/platform/linux/window_controls.h). It returns an error for a handle that is not a
/// window.
pub fn titlebar_height(window: Handle) -> Result<f64, String> {
    // SAFETY: window is the address of a GtkWindow.
    let row = unsafe { main_windowTitlebarHeight(window) };
    if row >= 0.0 {
        Ok(row)
    } else {
        Err("the handle is not a GtkWindow, so it has no title bar".into())
    }
}

/// Checks the title bar height (pt) of the window, which changes nothing on Linux, and returns the failure text of the library for
/// a height that is not a positive finite number.
pub fn set_titlebar_height(window: Handle, height: f64) -> Result<(), String> {
    let mut failure = std::ptr::null_mut();
    // SAFETY: window is the address of a GtkWindow, and failure receives a text of the library on a failure.
    if unsafe { main_windowSetTitlebarHeight(window, height, &mut failure) } {
        return Ok(());
    }
    Err(owned_text(failure))
}

/// Reads the area of the window buttons in the page, which is empty on Linux.
pub fn controls(window: Handle) -> Frame {
    let mut rect = [0.0; 4];
    // SAFETY: window is the address of a GtkWindow, and rect holds the four values that the library writes.
    unsafe { main_windowControls(window, rect.as_mut_ptr()) };
    (rect[0], rect[1], rect[2], rect[3])
}

/// The function of an occlusion observation, which the library calls with whether the window is on screen.
struct OnScreenChanged(Box<dyn Fn(bool)>);

extern "C" fn on_screen_changed(context: *mut c_void, on_screen: bool) {
    // SAFETY: the context is the function of an observation that the library has not released.
    let changed = unsafe { &*(context as *const OnScreenChanged) };
    (changed.0)(on_screen);
}

extern "C" fn on_screen_released(context: *mut c_void) {
    // SAFETY: the library releases the context once, after its last change.
    drop(unsafe { Box::from_raw(context as *mut OnScreenChanged) });
}

/// Calls changed on the main thread with whether the window is on screen each time that state changes; the library judges it
/// from the stacking of the X server (window_observation_linux.h). The observation ends with the window, and the library then
/// releases changed.
pub fn observe_occlusion(window: Handle, changed: Box<dyn Fn(bool)>) -> Result<(), String> {
    let context = Box::into_raw(Box::new(OnScreenChanged(changed))) as *mut c_void;
    // SAFETY: window is the address of a GtkWindow, and the library keeps the context until it calls on_screen_released.
    if unsafe {
        main_sp_window_observe_occlusion(window, on_screen_changed, on_screen_released, context)
    } {
        return Ok(());
    }
    // SAFETY: the library refused the observation, so it holds no reference to the context.
    drop(unsafe { Box::from_raw(context as *mut OnScreenChanged) });
    Err("the window occlusion cannot be observed without a window".into())
}

/// The function that a full screen request answers.
type FullscreenDone = Box<dyn Fn(FullscreenResult, String)>;

/// Asks the window manager to put the top-level window of window into full screen or to take it out, and calls done once with
/// the answer (packages/native/src/platform/linux/window_fullscreen.h): the window manager reported the asked state, the request
/// was refused in its turn (a window that is not shown or is minimized, no window manager that supports
/// _NET_WM_STATE_FULLSCREEN, or a later request that replaced it), the window closed, or the X server failed a read or the
/// request.
pub fn fullscreen(window: Handle, on: bool, done: FullscreenDone) -> Result<(), String> {
    let context = Box::into_raw(Box::new(done)) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library answers an accepted request once through
    // native_fullscreen_done with the context.
    if unsafe { nativeWindowFullscreen(window, on, context) } {
        return Ok(());
    }
    // SAFETY: the library did not accept the request, so it holds no reference to the context.
    drop(unsafe { Box::from_raw(context as *mut FullscreenDone) });
    Err("the window does not support full screen: the handle is not a GtkWindow".into())
}

/// The callback native_fullscreen_done: the result of a request, whose values are those of FullscreenResult in its order, and
/// its static message, null for a request that ended in the asked state.
pub extern "C" fn fullscreen_done(context: usize, result: c_int, message: *mut c_char) {
    // SAFETY: context is the value that fullscreen passed with Box::into_raw, and the library answers each request once.
    let done = unsafe { Box::from_raw(context as *mut FullscreenDone) };
    let message = if message.is_null() {
        String::new()
    } else {
        // SAFETY: the message of a result is a static NUL-terminated text of the library.
        unsafe { CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned()
    };
    let result = match result {
        0 => FullscreenResult::Done,
        1 => FullscreenResult::Refused,
        2 => FullscreenResult::Closed,
        3 => FullscreenResult::Failed,
        other => panic!(
            "native_fullscreen_done delivered the result {other}, which window_fullscreen.h does not declare"
        ),
    };
    done(result, message);
}

/// The refresh rate (Hz) of the monitor that holds most of the window, or None when the window is on no monitor or the mode of
/// the monitor reports no rate, a reason that the library writes to the application log.
pub fn refresh_rate(window: Handle) -> Result<Option<u64>, String> {
    if window == 0 {
        return Err("window refresh rate: the window is gone".into());
    }
    // SAFETY: window is the address of a GtkWindow.
    match unsafe { main_sp_window_refresh_rate(window) } {
        0 => Ok(None),
        rate if rate > 0 => Ok(Some(rate as u64)),
        rate => Err(format!(
            "window refresh rate: the native read answered {rate}"
        )),
    }
}

/// Reads and releases a JSON text of the library whose failure the library wrote to the application log.
fn logged_facts(text: *mut c_char, what: &str) -> Result<Value, String> {
    if text.is_null() {
        return Err(format!(
            "{what}: the native library read no facts and wrote the reason to the application log"
        ));
    }
    // SAFETY: the library answers a NUL-terminated JSON text.
    let parsed = serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes())
        .map_err(|e| format!("{what}: {e}"));
    // SAFETY: the text was allocated by the library and is freed once.
    unsafe { sp_facts_free(text) };
    parsed
}

/// {name, iccSHA256} of the ICC profile that a colour manager declares for the monitor of the window, for one diagnostic query.
#[cfg(feature = "diagnostics")]
pub fn color_space(window: Handle) -> Result<Value, String> {
    // SAFETY: window is the address of a GtkWindow.
    logged_facts(
        unsafe { main_sp_window_color_space_facts(window) },
        "window color-space facts",
    )
}

/// The widget at window coordinates (x, y). The host looks for a web view in chain, so chain holds the web view that contains the
/// point, which the library answers as view, and is empty when no web view contains it; the leaf is the deepest mapped widget at
/// the point (window_facts.h).
pub fn hit(window: Handle, x: f64, y: f64) -> Result<Hit, String> {
    // SAFETY: window is the address of a GtkWindow.
    let facts = logged_facts(
        unsafe { main_sp_window_hit(window, x, y) },
        "window hit testing",
    )?;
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

/// Moves the top left of the window frame to screen coordinates.
pub fn move_to(window: Handle, x: f64, y: f64) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow.
    if unsafe { main_sp_window_move(window, x, y) } {
        return Ok(());
    }
    Err("window placement: the window is gone, the position is not one that X11 carries, or the X server refused the move; the native library wrote the reason to the application log".into())
}

/// Asks the window manager to order the window in front of the windows of its level.
pub fn raise(window: Handle) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow.
    if unsafe { main_sp_window_raise(window) } {
        return Ok(());
    }
    Err("the window is gone or not ordered in; the native library wrote the reason to the application log".into())
}

/// Asks the window manager to order the window behind the windows of its level.
pub fn lower(window: Handle) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow.
    if unsafe { main_sp_window_lower(window) } {
        return Ok(());
    }
    Err("the window is gone or not ordered in; the native library wrote the reason to the application log".into())
}

/// Asks GTK to iconify the window with minimized true and to deiconify it with false.
pub fn minimize(window: Handle, minimized: bool) -> Result<(), String> {
    // SAFETY: window is the address of a GtkWindow.
    if unsafe { main_sp_window_minimize(window, minimized) } {
        return Ok(());
    }
    Err("the window is gone; the native library wrote the reason to the application log".into())
}

/// The monitors of GDK [{x, y, width, height, scale, visible}].
pub fn screens() -> Result<Value, String> {
    // SAFETY: the function takes no arguments.
    logged_facts(unsafe { main_sp_screens() }, "display list")
}

/// The function of a hold of the dialogs, which each request of the hold calls with its number and its JSON.
struct DialogRequested(Box<dyn Fn(u64, String)>);

/// The function that receives the end of an answer of a dialog.
type DialogAnswered = Box<dyn FnOnce(Result<(), String>) + Send>;

/// The context of each hold of the dialogs that has not ended, by the hold. The library delivers no release of a context, so the
/// host frees it after the end of the hold, which delivers no request after it returned.
static DIALOG_HOLDS: Mutex<Option<HashMap<Handle, usize>>> = Mutex::new(None);

/// Holds the dialogs of the pages of the window (webview_dialogs.h): each request goes to requested with its number and its JSON,
/// on the main thread, and release_dialogs ends the hold. It fails when the window holds its dialogs already.
pub fn hold_dialogs(window: Handle, requested: Box<dyn Fn(u64, String)>) -> Result<Handle, String> {
    let context = Box::into_raw(Box::new(DialogRequested(requested))) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library keeps the context until the hold ends.
    let hold = unsafe { nativeWindowHoldDialogs(window, context) };
    if hold.is_null() {
        // SAFETY: the library refused the hold, so it holds no reference to the context.
        drop(unsafe { Box::from_raw(context as *mut DialogRequested) });
        return Err("the dialogs of the window are held already".into());
    }
    DIALOG_HOLDS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the contexts, each of which is added or removed whole; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(hold as Handle, context);
    Ok(hold as Handle)
}

/// Ends the hold of hold_dialogs: each of its requests that waits is answered as cancelled. The function of the hold is freed after
/// the end.
pub fn release_dialogs(hold: Handle) {
    // SAFETY: hold is a hold of hold_dialogs that has not ended.
    unsafe { main_sp_window_release_dialogs(hold as *mut c_void) };
    let context = DIALOG_HOLDS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the contexts, each of which is added or removed whole; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .remove(&hold);
    if let Some(context) = context {
        // SAFETY: the hold ended, so the library delivers no request with the context any more.
        drop(unsafe { Box::from_raw(context as *mut DialogRequested) });
    }
}

/// The callback native_dialog_requested: gives a request to the function of its hold.
pub extern "C" fn dialog_requested(context: usize, request: c_ulonglong, json: *mut c_char) {
    // SAFETY: the context is the function of a hold that has not ended.
    let requested = unsafe { &*(context as *const DialogRequested) };
    // SAFETY: the library passes a NUL-terminated text that it holds during the call.
    let json = unsafe { CStr::from_ptr(json) }
        .to_string_lossy()
        .into_owned();
    (requested.0)(request, json)
}

/// Answers the request with paths, or cancels it; answered receives once whether the answer was applied, for a download when the
/// file was written.
pub fn answer_dialog(request: u64, paths: Vec<String>, cancel: bool, answered: DialogAnswered) {
    let texts: Vec<CString> = match paths
        .iter()
        .map(|path| CString::new(path.as_str()))
        .collect::<Result<_, _>>()
    {
        Ok(texts) => texts,
        Err(_) => return answered(Err("a path holds a NUL byte".into())),
    };
    let mut pointers: Vec<*mut c_char> = texts
        .iter()
        .map(|text| text.as_ptr() as *mut c_char)
        .collect();
    let context = Box::into_raw(Box::new(answered)) as usize;
    // SAFETY: the library reads the paths during the call and answers the context once through native_dialog_answered.
    unsafe {
        nativeDialogAnswer(
            request,
            pointers.as_mut_ptr(),
            pointers.len(),
            cancel,
            context,
        )
    }
}

/// The callback native_dialog_answered: gives the end of an answer to its function, an error for a reason of the library.
pub extern "C" fn dialog_answered(context: usize, error: *mut c_char) {
    // SAFETY: the context is the function that answer_dialog passed with Box::into_raw, and the library answers each answer once.
    let answered = unsafe { Box::from_raw(context as *mut DialogAnswered) };
    answered(if error.is_null() {
        Ok(())
    } else {
        // SAFETY: the library passes a NUL-terminated text that it holds during the call.
        Err(unsafe { CStr::from_ptr(error) }
            .to_string_lossy()
            .into_owned())
    })
}
