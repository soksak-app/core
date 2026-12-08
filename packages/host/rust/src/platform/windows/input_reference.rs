//! The diagnostic input reference of Windows is an ordinary multiline edit control of the system, a child window of the window
//! above its web view, which compares the native keyboard input of a person with the keys that the document receives
//! (docs/spec/endpoint.md). The edit control takes the keys of its thread and the composition of the input method through IMM32,
//! which shows the composition outside the text of the control, so the document of the reference is its text with the composition
//! string at the caret. A wait is answered from a subclass of the control, which checks the state after the control handled each
//! message, so it follows the keys, the compositions and the text changes without polling.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, SetLastError, WIN32_ERROR, WPARAM};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::Input::Ime::{
    GCS_COMPSTR, GCS_CURSORPOS, ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext,
};
use ::windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW, SetWindowPos, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_DESTROY,
};
use ::windows::core::{HRESULT, PCWSTR, w};
use serde::Serialize;
use serde_json::{Value, json};

use super::window::{content_size, scale};
use crate::platform::Handle;

/// WS_CHILD, WS_VISIBLE, WS_BORDER, WS_VSCROLL, ES_MULTILINE, ES_AUTOVSCROLL and ES_WANTRETURN.
const REFERENCE_STYLE: u32 =
    0x4000_0000 | 0x1000_0000 | 0x0080_0000 | 0x0020_0000 | 0x0004 | 0x0040 | 0x1000;
/// The identifier of the subclass of an input reference.
const REFERENCE_SUBCLASS: usize = 0x5EF;
/// EM_GETSEL.
const EM_GET_SEL: u32 = 0x00B0;
const REFERENCE_INSET: f64 = 20.0;
const REFERENCE_WIDTH: f64 = 360.0;
const REFERENCE_HEIGHT: f64 = 160.0;

/// What answers a request of the input reference.
type Done = Box<dyn Fn(Result<Value, String>)>;

/// The open input reference of a window and its pending wait.
struct ReferenceState {
    edit: HWND,
    /// The pending wait, its document, and whether it also requires no composition.
    done: Option<Done>,
    expected: String,
    unmarked: bool,
}

thread_local! {
    /// The open input references by window. Only the UI thread reads and changes them.
    static REFERENCES: RefCell<HashMap<Handle, ReferenceState>> = RefCell::default();
}

/// A range in UTF-16 code units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ReferenceRange {
    pub location: usize,
    pub length: usize,
}

/// The place of the control in the client area of its window in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ReferenceFrame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The document of the reference: the text with the composition at the caret, the selection, which is the cursor of the composition
/// while one stands, and the range of the composition, or None.
pub fn reference_document(
    text: &[u16],
    selection_start: usize,
    selection_end: usize,
    composition: &[u16],
    cursor: usize,
) -> (String, ReferenceRange, Option<ReferenceRange>) {
    let selected = ReferenceRange {
        location: selection_start,
        length: selection_end - selection_start,
    };
    if composition.is_empty() {
        return (String::from_utf16_lossy(text), selected, None);
    }
    let document: Vec<u16> = [
        &text[..selection_start],
        composition,
        &text[selection_end..],
    ]
    .concat();
    (
        String::from_utf16_lossy(&document),
        ReferenceRange {
            location: selection_start + cursor,
            length: 0,
        },
        Some(ReferenceRange {
            location: selection_start,
            length: composition.len(),
        }),
    )
}

/// The frame of the control in a client area of width by height points: inset 20 points from its top left, at most 360 by 160 points
/// and 20 points from its right and bottom edges. A client area smaller than 80 by 80 points has no place.
pub fn reference_place(width: f64, height: f64) -> Result<ReferenceFrame, String> {
    if width < 80.0 || height < 80.0 {
        return Err("input reference requires a content area of at least 80 by 80 points".into());
    }
    Ok(ReferenceFrame {
        x: REFERENCE_INSET,
        y: REFERENCE_INSET,
        w: REFERENCE_WIDTH.min(width - 2.0 * REFERENCE_INSET),
        h: REFERENCE_HEIGHT.min(height - 2.0 * REFERENCE_INSET),
    })
}

/// The text of the control.
fn text(edit: HWND) -> Vec<u16> {
    let length = unsafe { GetWindowTextLengthW(edit) }.max(0) as usize;
    let mut buffer = vec![0u16; length + 1];
    let copied = unsafe { GetWindowTextW(edit, &mut buffer) }.max(0) as usize;
    buffer.truncate(copied);
    buffer
}

/// The composition string of the input context of the control and the cursor in it, empty without one.
fn composition(edit: HWND) -> (Vec<u16>, usize) {
    let context = unsafe { ImmGetContext(edit) };
    // A control without an input context, as on a system without an input method, has no composition.
    if context.is_invalid() {
        return (Vec::new(), 0);
    }
    let size = unsafe { ImmGetCompositionStringW(context, GCS_COMPSTR, None, 0) };
    let mut units = vec![0u16; (size.max(0) / 2) as usize];
    if !units.is_empty() {
        unsafe {
            ImmGetCompositionStringW(
                context,
                GCS_COMPSTR,
                Some(units.as_mut_ptr().cast()),
                size as u32,
            )
        };
    }
    let cursor = unsafe { ImmGetCompositionStringW(context, GCS_CURSORPOS, None, 0) };
    if !unsafe { ImmReleaseContext(edit, context) }.as_bool() {
        super::application_log::log_error(
            "input reference",
            format!(
                "the input context of the edit control {:#x} was not released",
                edit.0 as usize
            ),
        );
    }
    let cursor = (cursor.max(0) as usize).min(units.len());
    (units, cursor)
}

/// The reply of the reference of window with the control edit.
fn state(window: HWND, edit: HWND) -> Result<Value, String> {
    let (mut start, mut end) = (0u32, 0u32);
    // default: EM_GETSEL writes the selection into the two values and answers them packed as well.
    unsafe {
        SendMessageW(
            edit,
            EM_GET_SEL,
            Some(WPARAM(&raw mut start as usize)),
            Some(LPARAM(&raw mut end as isize)),
        )
    };
    let text = text(edit);
    let selection_end = (end as usize).min(text.len());
    let selection_start = (start as usize).min(selection_end);
    let (units, cursor) = composition(edit);
    let (document, selected, marked) =
        reference_document(&text, selection_start, selection_end, &units, cursor);
    let (width, height) = content_size(window)?;
    let frame = reference_place(width, height)?;
    let focus = unsafe { GetFocus() };
    Ok(json!({
        "open": true,
        "document": document,
        "selected": selected,
        "marked": marked,
        "focused": focus == edit,
        "inputContextCurrent": focus == edit && unsafe { GetForegroundWindow() } == window,
        "frame": frame,
    }))
}

/// Takes the pending wait of the reference of window out, with the handle of its control.
fn take_wait(window: Handle) -> Option<(HWND, Done)> {
    REFERENCES.with_borrow_mut(|references| {
        let reference = references.get_mut(&window)?;
        let done = reference.done.take()?;
        reference.expected.clear();
        Some((reference.edit, done))
    })
}

/// Answers the pending wait of the reference of window once the document equals its document, and for wait once no composition
/// stands.
fn check(window: Handle) {
    let Some((edit, expected, unmarked)) = REFERENCES.with_borrow(|references| {
        let reference = references.get(&window)?;
        reference.done.as_ref()?;
        Some((
            reference.edit,
            reference.expected.clone(),
            reference.unmarked,
        ))
    }) else {
        return;
    };
    if unmarked && !composition(edit).0.is_empty() {
        return;
    }
    let native = HWND(window as *mut c_void);
    let reached = match state(native, edit) {
        Ok(value) => value["document"] == Value::String(expected),
        Err(failure) => {
            if let Some((_, done)) = take_wait(window) {
                done(Err(failure));
            }
            return;
        }
    };
    if reached && let Some((edit, done)) = take_wait(window) {
        done(state(native, edit));
    }
}

/// The subclass procedure of an input reference: it checks the pending wait after the control handled each message, and the
/// destruction of the control, with its window or by close, ends the reference.
unsafe extern "system" fn reference_procedure(
    edit: HWND,
    message: u32,
    w_param: WPARAM,
    l_param: LPARAM,
    _: usize,
    window: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(edit, message, w_param, l_param) };
    let ours = REFERENCES.with_borrow(|references| {
        references
            .get(&window)
            .is_some_and(|reference| reference.edit == edit)
    });
    if !ours {
        return result;
    }
    if message == WM_DESTROY {
        let removed = REFERENCES.with_borrow_mut(|references| references.remove(&window));
        if let Some(done) = removed.and_then(|reference| reference.done) {
            done(Err(
                "input reference closed before the expected document".into()
            ));
        }
        // WM_DESTROY comes before WM_NCDESTROY, at which the system removes the subclasses that remain, so the subclass is still
        // there and a failed removal is a failure.
        if !unsafe { RemoveWindowSubclass(edit, Some(reference_procedure), REFERENCE_SUBCLASS) }
            .as_bool()
        {
            super::application_log::log_error(
                "input reference",
                format!(
                    "the subclass of the edit control {:#x} was not removed",
                    edit.0 as usize
                ),
            );
        }
        return result;
    }
    check(window);
    result
}

/// Creates the control in window, above the views of the window, without the focus.
fn open_reference(window: Handle) -> Result<(), String> {
    let native = HWND(window as *mut c_void);
    let (width, height) = content_size(native)?;
    let frame = reference_place(width, height)?;
    let scale = scale(native)?;
    let pixels = |points: f64| (points * scale).round() as i32;
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map_err(|e| format!("input reference: the module of the executable: {e}"))?;
    let edit = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("EDIT"),
            PCWSTR::null(),
            WINDOW_STYLE(REFERENCE_STYLE),
            pixels(frame.x),
            pixels(frame.y),
            pixels(frame.w),
            pixels(frame.h),
            Some(native),
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|e| format!("input reference: CreateWindowExW of the edit control: {e}"))?;
    // The control stands above the web view and the other child windows, which take the input of a point before the windows below, and
    // below the window buttons of the window.
    let placed = unsafe {
        SetWindowPos(
            edit,
            Some(super::window_buttons::top_place(native)),
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        )
    };
    let subclassed = placed
        .map_err(|e| format!("input reference: the order of the edit control: {e}"))
        .and_then(|()| {
            unsafe {
                SetWindowSubclass(edit, Some(reference_procedure), REFERENCE_SUBCLASS, window)
            }
            .as_bool()
            .then_some(())
            .ok_or_else(|| "input reference: the edit control was not subclassed".to_string())
        });
    if let Err(failure) = subclassed {
        return Err(match unsafe { DestroyWindow(edit) } {
            Ok(()) => failure,
            Err(error) => format!("{failure}; the edit control was not destroyed: {error}"),
        });
    }
    REFERENCES.with_borrow_mut(|references| {
        references.insert(
            window,
            ReferenceState {
                edit,
                done: None,
                expected: String::new(),
                unmarked: false,
            },
        )
    });
    Ok(())
}

/// The control of the reference of window, while it is open.
fn edit_of(window: Handle) -> Option<HWND> {
    REFERENCES.with_borrow(|references| references.get(&window).map(|reference| reference.edit))
}

/// Opens, reads, focuses, waits for or closes the input reference of window and answers done once. Call it on the UI thread.
pub fn call(window: Handle, action: &str, document: Option<&str>, done: Done) {
    // The edit control holds its text as a NUL-terminated string, so a document with a NUL is a text that no control holds, and
    // the wait for it would never end.
    if action.contains('\0') || document.is_some_and(|document| document.contains('\0')) {
        done(Err(
            "input reference action and document cannot contain NUL".into(),
        ));
        return;
    }
    if !matches!(
        action,
        "open" | "read" | "focus" | "wait-document" | "wait" | "close"
    ) {
        done(Err(
            "input reference action must be open, read, focus, wait-document, wait or close".into(),
        ));
        return;
    }
    let waits = matches!(action, "wait" | "wait-document");
    if waits != document.is_some() {
        done(Err("input reference document is required only for wait-document and wait and must be valid UTF-8".into()));
        return;
    }
    let native = HWND(window as *mut c_void);
    let closed = json!({"open": false});
    match action {
        "close" => {
            let removed = REFERENCES.with_borrow_mut(|references| references.remove(&window));
            if let Some(reference) = removed {
                if let Some(waiting) = reference.done {
                    waiting(Err(
                        "input reference closed before the expected document".into()
                    ));
                }
                // The destruction of the control ends its subclass.
                if let Err(error) = unsafe { DestroyWindow(reference.edit) } {
                    done(Err(format!(
                        "input reference: the edit control was not destroyed: {error}"
                    )));
                    return;
                }
            }
            done(Ok(closed));
            return;
        }
        "open" if edit_of(window).is_none() => {
            if let Err(failure) = open_reference(window) {
                done(Err(failure));
                return;
            }
        }
        "focus" => {
            let Some(edit) = edit_of(window) else {
                done(Err("input reference is closed".into()));
                return;
            };
            // SetFocus answers the window that had the focus, or no window with the last error, which it sets only when it fails,
            // so the last error is cleared before the call; the read of the focus after it is the outcome.
            // SAFETY: SetLastError only writes the error of this thread.
            unsafe { SetLastError(WIN32_ERROR(0)) };
            let answer = unsafe { SetFocus(Some(edit)) };
            let focus = unsafe { GetFocus() };
            if focus != edit {
                let answered = match answer {
                    Ok(previous) => {
                        format!("the window {:#x} that had the focus", previous.0 as usize)
                    }
                    Err(error) if error.code() == HRESULT(0) => {
                        "no window that had the focus".to_string()
                    }
                    Err(error) => error.to_string(),
                };
                done(Err(format!(
                    "input reference refused the focus: the focus is {:#x}, and SetFocus answered {answered}",
                    focus.0 as usize
                )));
                return;
            }
        }
        _ => {}
    }
    let Some(edit) = edit_of(window) else {
        done(if waits {
            Err("input reference is closed".into())
        } else {
            Ok(closed)
        });
        return;
    };
    if !waits {
        done(state(native, edit));
        return;
    }
    let pending = REFERENCES.with_borrow_mut(|references| {
        let reference = references.get_mut(&window)?;
        if reference.done.is_some() {
            return Some(done);
        }
        reference.done = Some(done);
        // default: a wait always carries its document, which the request checked above
        reference.expected = document.unwrap_or_default().to_string();
        reference.unmarked = action == "wait";
        None
    });
    if let Some(done) = pending {
        done(Err("input reference already has a pending wait".into()));
        return;
    }
    check(window);
}

/// Ends the pending wait of the reference of window, naming reason and the state in its failure. Call it on the UI thread.
pub fn end(window: Handle, reason: &str) {
    let Some((edit, done)) = take_wait(window) else {
        return;
    };
    let state = match state(HWND(window as *mut c_void), edit) {
        Ok(value) => value.to_string(),
        // A failed read of the state is named in its place.
        Err(failure) => failure,
    };
    done(Err(format!(
        "input reference did not reach the expected document before {reason}: {state}"
    )));
}
