//! Pointer and key input of a WebView2, through its DevTools protocol. It uses no real input and needs no system focus,
//! so a window behind others takes it. SendInput is not used.

use std::time::Duration;

use ::windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;

use super::foreground_wait_windows::foreground_of_ui_thread;
use super::ui_thread::error;
use super::webview::{View, view_of};
use crate::platform::devtools_input::{Answer, key_call, pointer_delivery};
use crate::platform::{Delivery, Handle, Key, Pointer};

/// How long a key may stay uncompleted before the next input reports it.
const KEY_WAIT: Duration = Duration::from_secs(10);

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

/// Queues a key input. The next input reports a call that failed, because this call answers on the UI thread before the call ends. Call it
/// on the UI thread.
pub fn key(window: Handle, key: &Key) -> Result<Delivery, String> {
    let view = view_of(window)?;
    let call = match key_call(key) {
        Ok(call) => call,
        Err(delivery) => return Ok(delivery),
    };
    view.queue.push(call, KEY_WAIT, None)?;
    Ok(Delivery::Delivered)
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
    let window = view.window;
    crate::platform::foreground_wait::wait_foreground(
        window,
        foreground_of_ui_thread(),
        timeout,
        Box::new(move |result| {
            done(result.and_then(|()| {
                unsafe {
                    view.controller
                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
                }
                .map_err(|e| error("web view focus", e))
            }))
        }),
    );
    Ok(())
}
