//! Pointer and key input of a WebView2. The pointer and the keys of an application that is not active go through its DevTools
//! protocol, which uses no real input and needs no system focus, so a window behind others takes them; the keys of the foreground
//! window go through the input of the system (system_keys.rs).

use std::rc::Rc;
use std::time::{Duration, Instant};

use ::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
use serde_json::json;
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;

use super::system_keys::{KeyRoute, foreground_key_route, send_keys, system_keys};
use super::ui_thread::{after_on_ui_thread, error};
use super::webview::{View, view_of};
use crate::event_log::Level;
use crate::event_record::emit_native;
use crate::platform::devtools_input::{
    Answer, Call, PHASE_PRESS, end_virtual_key, key_call, pointer_delivery, push_input, text_calls,
};
use crate::platform::{Delivery, Handle, Key, Pointer, TextInput};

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
    push_input(&view.queue, call, receive, Some(answer))
}

/// Delivers a key input. In the foreground window it gives the system the keys of a person (system_keys.rs), while another window of
/// the application is the foreground window it refuses the key, and in an application that is not active it queues the key through
/// the DevTools protocol of the web view of the window; the next input reports a protocol call that failed, because this call answers
/// on the UI thread before the call ends. While the keys of the window wait, the key waits with them and goes when
/// the wait ends (keyboard.rs). Call it on the UI thread.
pub fn key(window: Handle, key: &Key) -> Result<Delivery, String> {
    let view = view_of(window)?;
    match foreground_key_route(window) {
        KeyRoute::System => {
            // default: a key without given text types the text of the key itself
            let text = key.text.as_deref().unwrap_or("");
            let events = match system_keys(&key.key, text, key.modifiers, key.down) {
                Ok(events) => events,
                Err(reason) => return Ok(Delivery::Rejected(reason)),
            };
            if super::keyboard::keys_wait(window) {
                super::keyboard::wait_key(
                    window,
                    Box::new(move || {
                        if let Err(failure) = send_keys(&events) {
                            crate::application_log::log_error("input.key", failure);
                        }
                    }),
                );
                return Ok(Delivery::Delivered);
            }
            send_keys(&events)?;
            return Ok(Delivery::Delivered);
        }
        KeyRoute::Refused => return Ok(Delivery::Inactive),
        KeyRoute::Protocol => {}
    }
    let call = match key_call(key) {
        Ok(call) => call,
        Err(delivery) => return Ok(delivery),
    };
    if super::keyboard::keys_wait(window) {
        super::keyboard::wait_key(window, Box::new(move || deliver_waited_key(window, call)));
        return Ok(Delivery::Delivered);
    }
    push_input(&view.queue, call, KEY_WAIT, None)?;
    Ok(Delivery::Delivered)
}

/// Queues a key that waited to the web view that the window has when the wait ends; a key that cannot go is reported.
fn deliver_waited_key(window: Handle, call: Call) {
    if let Err(failure) =
        view_of(window).and_then(|view| push_input(&view.queue, call, KEY_WAIT, None))
    {
        crate::application_log::log_error("input.key", failure);
    }
}

/// Queues one step of a composition through the DevTools protocol of the web view of the window (text_calls), which gives it to the
/// focused element of the page in any window, as the input method gives it. The next input reports a call that failed, because this
/// call answers on the UI thread before the call ends. Call it on the UI thread.
pub fn text(window: Handle, input: &TextInput) -> Result<Delivery, String> {
    let view = view_of(window)?;
    let (calls, marked) = match text_calls(input, &view.marked.borrow()) {
        Ok(step) => step,
        Err(delivery) => return Ok(delivery),
    };
    for call in calls {
        push_input(&view.queue, call, KEY_WAIT, None)?;
    }
    *view.marked.borrow_mut() = marked;
    Ok(Delivery::Delivered)
}

/// Ends the virtual key window, the web view whose page the DevTools protocol makes count as active, with the reason of its ender;
/// without one it does nothing (end_virtual_key). Call it on the UI thread.
pub fn virtual_key_end(reason: &str) -> Result<(), String> {
    end_virtual_key(reason, KEY_WAIT)
}

/// Records that the system refused the foreground that activate asked for, as the record native.record.info of both hosts. The
/// refusal is no failure: a run that a person checks asks for the foreground, and the wait of activate answers whether it came.
fn foreground_asked(set: bool) {
    if !set {
        emit_native(
            Level::Info,
            "native.record.info",
            json!({"where": "activation", "text": "the system refused the foreground"}),
        );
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
    foreground_asked(unsafe { SetForegroundWindow(view.window) }.as_bool());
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

#[cfg(test)]
#[path = "input_test.rs"]
mod tests;
