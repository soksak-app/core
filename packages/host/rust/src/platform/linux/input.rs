//! Native input delivery and window activation through the input functions of the native library (host_api_input.h). Each
//! function runs its native call on the main thread through hostRunOnMain, and the library answers a delivery and an activation
//! through the callbacks input_delivered and input_activated with the context that the call took (callback_handlers.rs). The
//! watch of the presses over the surface hosts answers through surface_pressed and surface_point with its owner.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};

use super::super::{
    ButtonHeld, Delivery, FrontmostApplication, Handle, Key, Pointer, PointerHeld, TextInput,
};

unsafe extern "C" {
    fn activateWindowAt(window: usize, x: f64, y: f64, handle: usize);
    fn injectPointer(
        window: usize,
        pointer: *mut c_char,
        x: f64,
        y: f64,
        phase: c_int,
        button: c_int,
        delta_x: f64,
        delta_y: f64,
        clicks: c_int,
        handle: usize,
    );
    fn main_sp_input_key(
        window: usize,
        key: *const c_char,
        text: *const c_char,
        modifiers: u32,
        down: bool,
        reason: *mut *const c_char,
    ) -> c_int;
    fn main_sp_input_virtual_end(reason: *const c_char);
    fn surfaceWatchMouse(window: usize, owner: usize) -> usize;
    fn surfaceUnwatchMouse(monitor: usize);
    fn main_sp_input_text(
        window: usize,
        phase: c_int,
        text: *const c_char,
        selection_start: std::ffi::c_long,
        selection_length: std::ffi::c_long,
        replacement_start: std::ffi::c_long,
        replacement_length: std::ffi::c_long,
    ) -> c_int;
}

/// The receivers of one watch of surfaceWatchMouse, whose address is the owner of the watch.
struct Watch {
    pressed: Box<dyn Fn(Vec<Handle>) -> bool>,
    pointed: Box<dyn Fn(u8, f64, f64)>,
}

thread_local! {
    /// The owner of each watch by its monitor. The library runs the callbacks of a watch on the main thread, which also starts
    /// and ends the watches.
    static WATCHES: RefCell<HashMap<Handle, usize>> = RefCell::new(HashMap::new());
}

/// The callback surface_pressed: gives the surface host of a press to the watch of owner. The library already decided that the
/// view is a surface host, so the answer of pressed is not used.
pub extern "C" fn surface_pressed(owner: usize, view: *mut c_void) {
    // SAFETY: owner is the address of the Watch that watch made, which unwatch frees after the library ended the watch.
    let watch = unsafe { &*(owner as *const Watch) };
    (watch.pressed)(vec![view as Handle]);
}

/// The callback surface_point: gives a step of the drag of a press over a surface host to the watch of owner.
pub extern "C" fn surface_point(owner: usize, phase: c_int, x: f64, y: f64) {
    // SAFETY: as in surface_pressed.
    let watch = unsafe { &*(owner as *const Watch) };
    let Ok(phase) = u8::try_from(phase) else {
        panic!("surface_point reported the unknown phase {phase}");
    };
    (watch.pointed)(phase, x, y);
}

/// Watches the presses of the left button over the surface hosts of the window and their drags, and returns the monitor. pressed
/// receives the surface host of a press, and pointed the phases of its drag (0 press, 1 move, 2 release) in the coordinates of
/// the page of the main web view. Call it on the main thread.
pub fn watch(
    window: Handle,
    pressed: Box<dyn Fn(Vec<Handle>) -> bool>,
    pointed: Box<dyn Fn(u8, f64, f64)>,
) -> Result<Handle, String> {
    let owner = Box::into_raw(Box::new(Watch { pressed, pointed })) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library keeps owner as a number until surfaceUnwatchMouse.
    let monitor = unsafe { surfaceWatchMouse(window, owner) };
    if monitor == 0 {
        // SAFETY: the library refused the watch, so it holds no reference to owner.
        drop(unsafe { Box::from_raw(owner as *mut Watch) });
        return Err(format!(
            "surfaceWatchMouse refused the window {window:#x}, which is no GTK window"
        ));
    }
    WATCHES.with(|watches| watches.borrow_mut().insert(monitor, owner));
    Ok(monitor)
}

/// Ends the watch of monitor and frees its receivers. A monitor that no watch holds returns an error. Call it on the main thread.
pub fn unwatch(monitor: Handle) -> Result<(), String> {
    let owner = WATCHES
        .with(|watches| watches.borrow_mut().remove(&monitor))
        .ok_or_else(|| format!("the monitor {monitor:#x} names no surface input watch"))?;
    // SAFETY: monitor is a watch of the library that has not ended; the library runs no callback of it after this call, because
    // the callbacks run on the main thread, which runs this call.
    unsafe { surfaceUnwatchMouse(monitor) };
    // SAFETY: owner is the Watch of the ended watch.
    drop(unsafe { Box::from_raw(owner as *mut Watch) });
    Ok(())
}

/// The result value of sp_input_pointer (input_inject.h).
const SP_INPUT_DELIVERED: i32 = 0;
const SP_INPUT_REJECTED: i32 = 1;
const SP_INPUT_INACTIVE: i32 = 2;
const SP_INPUT_UNRECEIVED: i32 = 3;
const SP_INPUT_BUTTON_HELD: i32 = 4;
const SP_INPUT_PRESS_OPEN: i32 = 5;
const SP_INPUT_POINTER_HELD: i32 = 6;
const SP_INPUT_RESIZE_EDGE: i32 = 7;
const SP_INPUT_INTERRUPTED: i32 = 8;

/// sp_input_held of packages/native. The state of the attempt that was rejected with SP_INPUT_REJECTED, SP_INPUT_BUTTON_HELD,
/// SP_INPUT_POINTER_HELD, SP_INPUT_RESIZE_EDGE or SP_INPUT_INTERRUPTED.
#[repr(C)]
pub struct SpInputHeld {
    pub(super) mask: u64,
    /// The pid of the frontmost application. It is -1 when there is no frontmost application.
    pub(super) pid: i32,
    /// The bundle identifier. It is NULL when there is none.
    pub(super) bundle_identifier: *const c_char,
    /// The pointer that holds the press of an SP_INPUT_POINTER_HELD rejection.
    pub(super) pointer: *const c_char,
    /// The state that the press of that pointer holds, the message of an SP_INPUT_RESIZE_EDGE or SP_INPUT_INTERRUPTED refusal,
    /// or the reason of an SP_INPUT_REJECTED refusal.
    pub(super) reason: *const c_char,
}

pub(super) type Delivered = Box<dyn FnOnce(Delivery, Option<Handle>) + Send>;

/// The callback input_delivered. view is the web view that a delivered press or release reached, and 0 for other input or another
/// result.
pub extern "C" fn delivered(context: usize, result: c_int, held: *mut SpInputHeld, view: usize) {
    // SAFETY: context is the value that pointer passed with Box::into_raw, and the library answers each call once.
    let done = unsafe { Box::from_raw(context as *mut Delivered) };
    let view = (result == SP_INPUT_DELIVERED && view != 0).then_some(view as Handle);
    // SAFETY: the library keeps held valid until the callback returns.
    done(delivery(result, unsafe { held.as_ref() }), view);
}

/// The delivery of a result of sp_input_pointer_then and its state. The library passes held only for SP_INPUT_REJECTED,
/// SP_INPUT_BUTTON_HELD, SP_INPUT_POINTER_HELD, SP_INPUT_RESIZE_EDGE and SP_INPUT_INTERRUPTED; a notification of one of them
/// without its state, or of another result, is a contract violation of the library, so it stops and names the violation.
pub(super) fn delivery(result: i32, held: Option<&SpInputHeld>) -> Delivery {
    match result {
        SP_INPUT_DELIVERED => Delivery::Delivered,
        SP_INPUT_INACTIVE => Delivery::Inactive,
        SP_INPUT_UNRECEIVED => Delivery::Unreceived,
        SP_INPUT_BUTTON_HELD => Delivery::ButtonHeld(button_held(
            held.expect("sp_input_pointer_then reported SP_INPUT_BUTTON_HELD without its state"),
        )),
        SP_INPUT_PRESS_OPEN => Delivery::PressOpen,
        SP_INPUT_POINTER_HELD => Delivery::PointerHeld(pointer_held(
            held.expect("sp_input_pointer_then reported SP_INPUT_POINTER_HELD without its state"),
        )),
        SP_INPUT_RESIZE_EDGE => Delivery::ResizeEdge(held_text(
            held.expect("sp_input_pointer_then reported SP_INPUT_RESIZE_EDGE without its state"),
            "SP_INPUT_RESIZE_EDGE without its message",
        )),
        SP_INPUT_INTERRUPTED => Delivery::Interrupted(held_text(
            held.expect("sp_input_pointer_then reported SP_INPUT_INTERRUPTED without its state"),
            "SP_INPUT_INTERRUPTED without its message",
        )),
        SP_INPUT_REJECTED => Delivery::Rejected(held_text(
            held.expect("sp_input_pointer_then reported SP_INPUT_REJECTED without its state"),
            "SP_INPUT_REJECTED without its reason",
        )),
        other => panic!("sp_input_pointer_then reported the unknown result {other}"),
    }
}

/// Reads the reason of sp_input_held: the message of an SP_INPUT_RESIZE_EDGE or SP_INPUT_INTERRUPTED refusal or the reason of an
/// SP_INPUT_REJECTED refusal. A notification without it is a contract violation of the library, so it stops and names the
/// violation, which missing states.
fn held_text(held: &SpInputHeld, missing: &str) -> String {
    if held.reason.is_null() {
        panic!("sp_input_pointer_then reported {missing}");
    }
    // SAFETY: the reason is a NUL-terminated text that the library keeps valid until the callback returns.
    unsafe { CStr::from_ptr(held.reason) }
        .to_string_lossy()
        .into_owned()
}

/// Reads the pointer and the reason of sp_input_held. A notification of SP_INPUT_POINTER_HELD without them is a contract
/// violation of the library, so it stops and names the violation.
fn pointer_held(held: &SpInputHeld) -> PointerHeld {
    if held.pointer.is_null() || held.reason.is_null() {
        panic!(
            "sp_input_pointer_then reported SP_INPUT_POINTER_HELD without its pointer and reason"
        );
    }
    let text = |value: *const c_char| {
        // SAFETY: both texts are NUL-terminated and valid until the callback returns.
        unsafe { CStr::from_ptr(value) }
            .to_string_lossy()
            .into_owned()
    };
    PointerHeld {
        pointer: text(held.pointer),
        reason: text(held.reason),
    }
}

/// Reads sp_input_held. When pid is -1, there is no frontmost application.
fn button_held(held: &SpInputHeld) -> ButtonHeld {
    let frontmost = (held.pid >= 0).then(|| FrontmostApplication {
        bundle_identifier: (!held.bundle_identifier.is_null()).then(|| {
            // SAFETY: the identifier is a NUL-terminated text that is valid until the callback returns.
            unsafe { CStr::from_ptr(held.bundle_identifier) }
                .to_string_lossy()
                .into_owned()
        }),
        pid: held.pid,
    });
    ButtonHeld {
        mask: held.mask,
        frontmost,
    }
}

/// Delivers pointer input to the window and reports the result with done. A press and a release are reported after the
/// document received them, or as unreceived at the event that ended the wait without the receipt. A pointer name that holds a
/// NUL character returns an error and does not call done.
pub fn pointer(window: Handle, pointer: Pointer, done: Delivered) -> Result<(), String> {
    let name = CString::new(pointer.pointer).map_err(|error| {
        format!("pointer input: the pointer name holds a NUL character: {error}")
    })?;
    // injectPointer frees the name with free after the delivery took it, so the name is a copy that malloc allocated.
    // SAFETY: name is a NUL-terminated text.
    let owned = unsafe { libc::strdup(name.as_ptr()) };
    if owned.is_null() {
        return Err("pointer input: no memory for the copy of the pointer name".into());
    }
    let context = Box::into_raw(Box::new(done)) as usize;
    // SAFETY: window is the address of a GtkWindow, owned is a malloc copy that the library frees, and the library answers the
    // context once through input_delivered.
    unsafe {
        injectPointer(
            window,
            owned,
            pointer.x,
            pointer.y,
            pointer.phase,
            pointer.button,
            pointer.delta_x,
            pointer.delta_y,
            pointer.clicks,
            context,
        )
    };
    Ok(())
}

pub(super) type Activated = Box<dyn FnOnce(Result<(), String>) + Send>;

/// The result value of sp_input_activate (input_inject.h).
const SP_ACTIVATE_DONE: i32 = 0;
const SP_ACTIVATE_NOT_KEY: i32 = 3;
const SP_ACTIVATE_PENDING: i32 = 4;
const SP_ACTIVATE_LOST: i32 = 5;

/// The callback input_activated.
pub extern "C" fn activated(context: usize, result: c_int, frontmost: *mut c_char) {
    // SAFETY: context is the value that activate passed with Box::into_raw, and the library answers each call once.
    let done = unsafe { Box::from_raw(context as *mut Activated) };
    let frontmost = if frontmost.is_null() {
        "unknown".to_string()
    } else {
        // SAFETY: the name is a NUL-terminated text that is valid until the callback returns.
        unsafe { CStr::from_ptr(frontmost) }
            .to_string_lossy()
            .into_owned()
    };
    done(activation_result(result, &frontmost));
}

/// Converts the activation result into an error that states the stopped stage and the frontmost application.
pub(super) fn activation_result(result: i32, frontmost: &str) -> Result<(), String> {
    match result {
        SP_ACTIVATE_DONE => Ok(()),
        SP_ACTIVATE_NOT_KEY => Err(format!(
            "the window did not become key; the frontmost application is {frontmost}"
        )),
        SP_ACTIVATE_PENDING => Err(format!(
            "the webviews did not apply the active state; the frontmost application is {frontmost}"
        )),
        SP_ACTIVATE_LOST => Err(format!(
            "the window lost activation before the webviews applied the active state; the frontmost application is {frontmost}"
        )),
        _ => Err("the window cannot be activated".to_string()),
    }
}

/// Makes the window the key window of an application that answers as active, without activating the application, and then calls
/// done when the web views of the window applied the active state or an event ended the wait.
pub fn activate(window: Handle, x: f64, y: f64, done: Activated) {
    let context = Box::into_raw(Box::new(done)) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library answers the context once through input_activated.
    unsafe { activateWindowAt(window, x, y, context) }
}

/// Ends the virtual key window with the reason of its ender; the native side is idempotent and keeps the reason. A reason that
/// contains a NUL character returns an error.
pub fn virtual_end(reason: &str) -> Result<(), String> {
    let held = CString::new(reason).map_err(|e| e.to_string())?;
    // SAFETY: held is a NUL-terminated text that lives until the call returns.
    unsafe { main_sp_input_virtual_end(held.as_ptr()) };
    Ok(())
}

/// Delivers key input to the window and returns whether it was delivered, with the reason that the library judged for a refusal. A
/// key name or a string that contains a NUL character returns an error.
pub fn key(window: Handle, key: &Key) -> Result<Delivery, String> {
    let name = CString::new(key.key.as_str()).map_err(|e| e.to_string())?;
    let text = key
        .text
        .as_deref()
        .map(CString::new)
        .transpose()
        .map_err(|e| e.to_string())?;
    let text = text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr());
    let mut reason: *const c_char = std::ptr::null();
    // SAFETY: window is the address of a GtkWindow, both texts live until the call returns, and the library sets reason to a static
    // text.
    let result = unsafe {
        main_sp_input_key(
            window,
            name.as_ptr(),
            text,
            key.modifiers,
            key.down,
            &mut reason,
        )
    };
    Ok(key_delivery(result, reason))
}

/// Gives one step of a composition to the focus of window: an image region or a web view (input_inject.h sp_input_text). A
/// text that contains a NUL character returns an error.
pub fn text(window: Handle, text: &TextInput) -> Result<Delivery, String> {
    let typed = text
        .text
        .as_deref()
        .map(CString::new)
        .transpose()
        .map_err(|e| e.to_string())?;
    let typed = typed
        .as_ref()
        .map_or(std::ptr::null(), |typed| typed.as_ptr());
    // SAFETY: window is the address of a GtkWindow, which the library checks, and the text lives until the call returns.
    let result = unsafe {
        main_sp_input_text(
            window,
            text.phase as c_int,
            typed,
            text.selection_start as std::ffi::c_long,
            text.selection_length as std::ffi::c_long,
            text.replacement_start as std::ffi::c_long,
            text.replacement_length as std::ffi::c_long,
        )
    };
    Ok(text_delivery(result))
}

/// The delivery of a result of sp_input_text. The answer carries no reason: the library writes the reason of a refusal to the
/// application log, which the rejection names.
pub(super) fn text_delivery(result: i32) -> Delivery {
    match result {
        SP_INPUT_DELIVERED => Delivery::Delivered,
        SP_INPUT_INACTIVE => Delivery::Inactive,
        SP_INPUT_REJECTED => Delivery::Rejected(
            "the step of the composition was refused; the application log states the reason".into(),
        ),
        other => panic!("sp_input_text answered the unknown result {other}"),
    }
}

/// The delivery of a result of sp_input_key with its reason. The library sets the reason of every answer, so an answer without it
/// is a contract violation of the library, which stops and names the violation.
pub(super) fn key_delivery(result: i32, reason: *const c_char) -> Delivery {
    if reason.is_null() {
        panic!("sp_input_key answered without its reason");
    }
    // SAFETY: the reason is a static NUL-terminated text of the library.
    let reason = unsafe { CStr::from_ptr(reason) }
        .to_string_lossy()
        .into_owned();
    match result {
        SP_INPUT_DELIVERED => Delivery::Delivered,
        SP_INPUT_INACTIVE => Delivery::Inactive,
        SP_INPUT_REJECTED => Delivery::Rejected(reason),
        other => panic!("sp_input_key answered the unknown result {other}"),
    }
}
