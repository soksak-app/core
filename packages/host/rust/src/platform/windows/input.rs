//! Pointer and key input of a WebView2, through its DevTools protocol. It uses no real input and needs no system focus,
//! so a window behind others takes it. SendInput is not used.

use std::rc::Rc;
use std::time::{Duration, Instant};

use ::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;

use super::ui_thread::{after_on_ui_thread, error};
use super::webview::{View, view_of};
use crate::platform::devtools_input::{Answer, Call, PHASE_PRESS, key_call, pointer_delivery};
use crate::platform::{Delivery, Handle, Key, Pointer};

/// How long a key may stay uncompleted before the next input reports it.
const KEY_WAIT: Duration = Duration::from_secs(10);
/// How often an activation reads the foreground window.
const ACTIVATE_STEP: Duration = Duration::from_millis(20);

/// Delivers a pointer input. Call it on the UI thread.
pub fn pointer(
    window: Handle,
    pointer: Pointer,
    receive: Duration,
    done: Box<dyn FnOnce(Delivery, Option<Handle>) + Send>,
) -> Result<(), String> {
    let view = view_of(window)?;
    let call = match view.presses.borrow().call(&pointer) {
        Ok(call) => call,
        Err(delivery) => {
            done(delivery, None);
            return Ok(());
        }
    };
    // A press of the window ends the wait for the decision of the workbench, so the keys that waited go before the press
    // (docs/spec/native-surfaces.md#keyboard-of-a-surface).
    if pointer.phase == PHASE_PRESS {
        super::keyboard::pressed(window);
    }
    let held = view.clone();
    let answer: Answer = Box::new(move |result| {
        match &result {
            Ok(()) => {
                held.presses
                    .borrow_mut()
                    .delivered(&pointer.pointer, pointer.phase, pointer.button)
            }
            Err(failure) => {
                crate::application_log::log_error("input.pointer", format!("{failure:?}"))
            }
        }
        // The web view of a Windows window holds the whole page; no native web view of a surface receives a press.
        done(pointer_delivery(&result), None);
    });
    view.queue.push(call, receive, Some(answer))
}

/// Queues a key input. The next input reports a call that failed, because this call answers on the UI thread before the call ends. While
/// the keys of the window wait, the key waits with them and goes to the web view of the window when the wait ends (keyboard.rs). Call it
/// on the UI thread.
pub fn key(window: Handle, key: &Key) -> Result<Delivery, String> {
    let view = view_of(window)?;
    let call = match key_call(key) {
        Ok(call) => call,
        Err(delivery) => return Ok(delivery),
    };
    if super::keyboard::keys_wait(window) {
        super::keyboard::wait_key(window, Box::new(move || deliver_waited_key(window, call)));
        return Ok(Delivery::Delivered);
    }
    view.queue.push(call, KEY_WAIT, None)?;
    Ok(Delivery::Delivered)
}

/// Queues a key that waited to the web view that the window has when the wait ends; a key that cannot go is reported.
fn deliver_waited_key(window: Handle, call: Call) {
    if let Err(failure) = view_of(window).and_then(|view| view.queue.push(call, KEY_WAIT, None)) {
        crate::application_log::log_error("input.key", failure);
    }
}

/// Asks the system for the foreground and gives the web view the focus. Input does not need it: a run that a person checks asks for it. The
/// system refuses a process that is not in front, and that refusal is the answer after timeout. Call it on the UI thread.
pub fn activate(
    window: Handle,
    timeout: Duration,
    done: Box<dyn FnOnce(Result<(), String>) + Send>,
) -> Result<(), String> {
    let view = view_of(window)?;
    if !unsafe { SetForegroundWindow(view.window) }.as_bool() {
        crate::application_log::log_info("activation", "the system refused the foreground");
    }
    check_activation(view, Instant::now() + timeout, timeout, done);
    Ok(())
}

fn check_activation(
    view: Rc<View>,
    deadline: Instant,
    timeout: Duration,
    done: Box<dyn FnOnce(Result<(), String>) + Send>,
) {
    if unsafe { GetForegroundWindow() } == view.window {
        done(
            unsafe {
                view.controller
                    .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
            }
            .map_err(|e| error("web view focus", e)),
        );
    } else if Instant::now() > deadline {
        done(Err(format!(
            "the system did not give the window the foreground within {timeout:?}"
        )));
    } else {
        // The timer keeps no cancel: this check ends by itself.
        drop(after_on_ui_thread(
            ACTIVATE_STEP,
            Box::new(move || check_activation(view, deadline, timeout, done)),
        ));
    }
}
