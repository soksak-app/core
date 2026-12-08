//! The keyboard of the workbench of a window on Windows (docs/spec/native-surfaces.md#keyboard-of-a-surface,
//! docs/spec/native-modals.md#keyboard), with the key wait of the other systems (window_keyboard.c of the native library on Linux).
//! The workbench of a window is its registered main web view, which takes the keyboard through ICoreWebView2Controller::MoveFocus, or,
//! in a window without one, the window itself, which takes it through SetFocus. A surface host of Windows holds no view, no document
//! region and no image region yet (F1798-90-8-5), and Windows holds no modal web view yet (F1798-90-8-8), so a move of the keyboard
//! to a surface gives it to the workbench of the window of the surface, as for a surface module of the main page, and only the modal
//! wait keeps the keyboard where it is.
//!
//! The key wait of a window keeps the keys that input_key gives the window while the decision of the workbench or a modal waits, and
//! gives them in their order to the input queue of the web view of the window when the last wait ends. No pointer input waits, and no
//! time or count ends a wait. The keys of a person go from the system to the window that holds the focus, which for a WebView2 is a
//! window of its browser process, and they do not wait yet (F1798-90-8-18). Call every function on the UI thread, which owns the
//! windows.

use std::cell::RefCell;
use std::collections::HashMap;

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{IsWindow, WM_DESTROY};
use serde_json::json;
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;

use super::application_log::log_error;
use super::ui_thread::error;
use crate::event_log::Level;
use crate::event_record::emit_native;
use crate::platform::Handle;

/// The identifier of the subclass procedure that drops the keyboard state of a window at its destruction.
const SUBCLASS: usize = 0x736f_6b6b;

/// The keyboard state of one window: whether its keys wait for the decision of the workbench or for a modal, the keys that wait in
/// their order, and whether a move of the keyboard was asked for, which the end of a modal runs. The state lives until the window is
/// destroyed.
#[derive(Default)]
struct Keyboard {
    decision: bool,
    modal: bool,
    keys: Vec<Box<dyn FnOnce()>>,
    moved: bool,
}

impl Keyboard {
    fn waiting(&self) -> bool {
        self.decision || self.modal
    }
}

thread_local! {
    /// The keyboard state of each window of the UI thread that has one.
    static KEYBOARDS: RefCell<HashMap<Handle, Keyboard>> = RefCell::default();
}

fn hwnd(window: Handle) -> HWND {
    HWND(window as *mut _)
}

fn exists(window: Handle) -> bool {
    unsafe { IsWindow(Some(hwnd(window))) }.as_bool()
}

/// Runs body with the keyboard state of window, which the first call creates; the destruction of the window drops it.
fn with_keyboard<T>(window: Handle, body: impl FnOnce(&mut Keyboard) -> T) -> Result<T, String> {
    let known = KEYBOARDS.with(|keyboards| keyboards.borrow().contains_key(&window));
    if !known && !unsafe { SetWindowSubclass(hwnd(window), Some(destroyed), SUBCLASS, 0) }.as_bool()
    {
        return Err(format!(
            "the window {window:#x} was not subclassed for its keyboard"
        ));
    }
    Ok(KEYBOARDS.with(|keyboards| body(keyboards.borrow_mut().entry(window).or_default())))
}

/// The subclass procedure of a window with a keyboard state: the destruction of the window drops its keys.
unsafe extern "system" fn destroyed(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_DESTROY {
        drop_keys(window.0 as Handle);
        // The removal of a subclass that the system already removed fails, and the window leaves either way.
        let _removed = unsafe { RemoveWindowSubclass(window, Some(destroyed), SUBCLASS) };
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Drops the keyboard state of a window that closes and records how many keys waited.
fn drop_keys(window: Handle) {
    let dropped = KEYBOARDS.with(|keyboards| keyboards.borrow_mut().remove(&window));
    if let Some(keyboard) = dropped {
        record_dropped_keys(keyboard.keys.len());
    }
}

/// Records the keys that a window that closed dropped.
fn record_dropped_keys(count: usize) {
    if count == 0 {
        return;
    }
    emit_native(
        Level::Warn,
        "native.keyboard.wait_dropped",
        json!({"count": count, "reason": "closed"}),
    );
}

/// Whether the keys of window wait.
pub(super) fn keys_wait(window: Handle) -> bool {
    KEYBOARDS.with(|keyboards| {
        keyboards
            .borrow()
            .get(&window)
            .is_some_and(Keyboard::waiting)
    })
}

/// Lets the key that deliver gives wait in the key wait of window, which keys_wait found open.
pub(super) fn wait_key(window: Handle, deliver: Box<dyn FnOnce()>) {
    KEYBOARDS.with(|keyboards| {
        if let Some(keyboard) = keyboards.borrow_mut().get_mut(&window) {
            keyboard.keys.push(deliver);
        }
    });
}

/// The wait of the keys of window at a delivery: None when the window closed, otherwise whether its keys wait again.
fn waiting_again(window: Handle) -> Option<bool> {
    KEYBOARDS.with(|keyboards| keyboards.borrow().get(&window).map(Keyboard::waiting))
}

/// Ends the key wait of window: the keys that waited go in their order. A key whose delivery lets the keys of the window wait again
/// waits again with the keys after it, ahead of the keys that came after them, and the destruction of the window during a delivery
/// drops the keys after it.
fn give_keys(window: Handle) {
    let keys = KEYBOARDS.with(|keyboards| match keyboards.borrow_mut().get_mut(&window) {
        Some(keyboard) => {
            keyboard.decision = false;
            keyboard.modal = false;
            std::mem::take(&mut keyboard.keys)
        }
        None => Vec::new(),
    });
    let mut keys = keys.into_iter();
    while let Some(deliver) = keys.next() {
        match waiting_again(window) {
            None => {
                record_dropped_keys(1 + keys.len());
                return;
            }
            Some(true) => {
                let mut rest: Vec<Box<dyn FnOnce()>> =
                    std::iter::once(deliver).chain(keys).collect();
                KEYBOARDS.with(|keyboards| {
                    if let Some(keyboard) = keyboards.borrow_mut().get_mut(&window) {
                        rest.append(&mut keyboard.keys);
                        keyboard.keys = rest;
                    }
                });
                return;
            }
            Some(false) => deliver(),
        }
    }
}

/// Ends the wait for the decision of window; the keys go when no modal waits.
fn end_decision(window: Handle) {
    let give = KEYBOARDS.with(|keyboards| match keyboards.borrow_mut().get_mut(&window) {
        Some(keyboard) if keyboard.waiting() => {
            keyboard.decision = false;
            !keyboard.modal
        }
        // silent: a window whose keys do not wait has no decision to end.
        _ => false,
    });
    if give {
        give_keys(window);
    }
}

/// Ends the wait for the decision of window at a press of the window, so the keys that waited go before the press. A modal wait keeps
/// the keys at a press.
pub(super) fn pressed(window: Handle) {
    let deciding = KEYBOARDS.with(|keyboards| {
        keyboards
            .borrow()
            .get(&window)
            .is_some_and(|keyboard| keyboard.waiting() && keyboard.decision)
    });
    if deciding {
        end_decision(window);
    }
}

/// Gives the keyboard of window to its workbench: the main web view, or the window itself without one. A window that closed takes no
/// keyboard, and the move then records no error (docs/spec/native-surfaces.md#keyboard-of-a-surface).
fn focus_workbench_now(window: Handle) {
    if !exists(window) {
        return;
    }
    // silent: a window without a main web view draws its workbench itself, and the window takes the keyboard below.
    if let Ok(view) = super::webview::view_of(window) {
        if let Err(failure) = unsafe {
            view.controller
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
        } {
            log_error("workbench keyboard", error("MoveFocus", failure));
        }
        return;
    }
    // SetFocus answers the earlier focus window, which may be none, and the focus that follows is the answer.
    let _previous = unsafe { SetFocus(Some(hwnd(window))) };
    let focus = unsafe { GetFocus() };
    if focus != hwnd(window) {
        log_error(
            "workbench keyboard",
            format!(
                "the window {window:#x} refused the keyboard; the window {:#x} holds it",
                focus.0 as Handle
            ),
        );
    }
}

/// Gives the keyboard of window to the workbench, or records the move while a modal waits; the end of the modal runs it. A failure
/// is written to the application log, as the other systems write it, and the call answers Ok.
pub fn focus_workbench(window: Handle) -> Result<(), String> {
    if !exists(window) {
        log_error(
            "workbench keyboard",
            format!("the move of the keyboard names no window: {window:#x}"),
        );
        return Ok(());
    }
    move_keyboard(window, "workbench keyboard");
    Ok(())
}

/// Gives the keyboard of its window to surface: to the workbench of the window of the surface, because the host holds nothing that
/// takes the keyboard, or records the move while a modal waits. A handle that names no surface host moves nothing. A failure is
/// written to the application log, as for the workbench, and the call answers Ok.
pub fn focus_surface(surface: Handle) -> Result<(), String> {
    match super::surface::window_of_surface(surface, "the keyboard") {
        Ok(window) => move_keyboard(window, "surface keyboard"),
        Err(failure) => log_error("surface keyboard", failure),
    }
    Ok(())
}

/// Gives the keyboard of window to its workbench, or records the move while a modal waits; place names the operation in a failure.
fn move_keyboard(window: Handle, place: &str) {
    match with_keyboard(window, |keyboard| {
        keyboard.moved = true;
        keyboard.modal
    }) {
        Ok(true) => {}
        Ok(false) => focus_workbench_now(window),
        Err(failure) => log_error(place, failure),
    }
}

/// Gives the keys of window that waited for the decision of its workbench, once no modal waits.
pub fn keys_decided(window: Handle) -> Result<(), String> {
    if !exists(window) {
        log_error(
            "workbench keyboard",
            format!("the decision of the keyboard names no window: {window:#x}"),
        );
        return Ok(());
    }
    end_decision(window);
    Ok(())
}

/// Gives the keys of window that waited for the decision of its workbench, which ended with its page.
pub fn keys_page_ended(window: Handle) -> Result<(), String> {
    if !exists(window) {
        log_error(
            "workbench keyboard",
            format!("the end of the page names no window: {window:#x}"),
        );
        return Ok(());
    }
    end_decision(window);
    Ok(())
}

/// Lets the keys of window wait from the show of a modal until modal_hold_end. An open modal wait stays as it is.
pub fn modal_hold(window: Handle) -> Result<(), String> {
    if !exists(window) {
        log_error(
            "modal keyboard",
            format!("the modal hold names no window: {window:#x}"),
        );
        return Ok(());
    }
    if let Err(failure) = with_keyboard(window, |keyboard| keyboard.modal = true) {
        log_error("modal keyboard", failure);
    }
    Ok(())
}

/// Ends the modal wait of window. Windows has no modal web view that takes the keyboard, so the keyboard goes to the last move that
/// came while the modal waited, and the keys go once the decision does not wait either. A window without a modal wait changes
/// nothing.
pub fn modal_hold_end(window: Handle) -> Result<(), String> {
    if !exists(window) {
        log_error(
            "modal keyboard",
            format!("the end of the modal hold names no window: {window:#x}"),
        );
        return Ok(());
    }
    let ended = KEYBOARDS.with(|keyboards| match keyboards.borrow_mut().get_mut(&window) {
        Some(keyboard) if keyboard.modal => {
            keyboard.modal = false;
            Some((keyboard.moved, keyboard.decision))
        }
        // silent: a window without a modal wait has nothing to end.
        _ => None,
    });
    let Some((moved, decision)) = ended else {
        return Ok(());
    };
    if moved {
        focus_workbench_now(window);
    }
    if !decision {
        give_keys(window);
    }
    Ok(())
}

/// Returns the keyboard of window to the workbench, which every move names on Windows, after its modal closed. While another modal
/// waits, the call changes nothing, and the end of that wait runs the last move.
pub fn keyboard_after_modal(window: Handle) -> Result<(), String> {
    if !exists(window) {
        log_error(
            "modal keyboard",
            format!("the return of the keyboard names no window: {window:#x}"),
        );
        return Ok(());
    }
    let modal = KEYBOARDS.with(|keyboards| {
        keyboards
            .borrow()
            .get(&window)
            .is_some_and(|keyboard| keyboard.modal)
    });
    if !modal {
        focus_workbench_now(window);
    }
    Ok(())
}

#[cfg(test)]
#[path = "keyboard_test.rs"]
mod tests;
