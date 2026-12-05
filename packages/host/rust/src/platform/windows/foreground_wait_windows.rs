//! The source of a wait for the foreground on the UI thread: GetForegroundWindow, an out-of-context EVENT_SYSTEM_FOREGROUND hook and
//! a timer of the UI thread.

use std::cell::RefCell;
use std::collections::HashMap;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, WINEVENT_OUTOFCONTEXT,
};

use super::ui_thread::after_on_ui_thread;
use crate::platform::foreground_wait::ForegroundSource;

thread_local! {
    /// The listener of each foreground hook. The hooks are out of context, so the system calls the callback in the message loop of
    /// the thread that set the hook, the UI thread, which owns this map.
    static HOOKS: RefCell<HashMap<usize, Box<dyn Fn()>>> = RefCell::default();
}

unsafe extern "system" fn foreground_changed(
    hook: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // The listener runs outside the borrow of the map, so it may stop its own hook.
    let listener = HOOKS.with(|hooks| hooks.borrow_mut().remove(&(hook.0 as usize)));
    if let Some(listener) = listener {
        listener();
        HOOKS.with(|hooks| {
            let mut hooks = hooks.borrow_mut();
            if STOPPED.with(|stopped| !stopped.borrow_mut().remove(&(hook.0 as usize))) {
                hooks.insert(hook.0 as usize, listener);
            }
        });
    }
}

thread_local! {
    /// The hooks that their listener stopped while it ran.
    static STOPPED: RefCell<std::collections::HashSet<usize>> = RefCell::default();
}

/// Calls changed at each EVENT_SYSTEM_FOREGROUND until the returned stop. Call it and the stop on the UI thread.
fn watch(changed: Box<dyn Fn()>) -> Result<Box<dyn FnOnce()>, String> {
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if hook.is_invalid() {
        return Err(format!(
            "SetWinEventHook: {}",
            ::windows::core::Error::from_thread()
        ));
    }
    let key = hook.0 as usize;
    HOOKS.with(|hooks| hooks.borrow_mut().insert(key, changed));
    Ok(Box::new(move || {
        let held = HOOKS
            .with(|hooks| hooks.borrow_mut().remove(&key))
            .is_some();
        if !held {
            // The listener of this hook runs now and is out of the map; it is not put back.
            STOPPED.with(|stopped| stopped.borrow_mut().insert(key));
        }
        if !unsafe { UnhookWinEvent(hook) }.as_bool() {
            // A hook that does not end calls a callback that finds no listener, so its failure is only recorded.
            crate::application_log::log_error(
                "foreground watch",
                ::windows::core::Error::from_thread(),
            );
        }
    }))
}

/// The source of a wait for the foreground on the UI thread.
pub(super) fn foreground_of_ui_thread() -> ForegroundSource<HWND> {
    ForegroundSource {
        read: Box::new(|| unsafe { GetForegroundWindow() }),
        watch: Box::new(watch),
        // timer port: the bound of a wait for the foreground, whose reason wait_foreground states at its call.
        after: Box::new(|wait, fire| after_on_ui_thread(wait, fire)),
    }
}
