//! The observations of the first responder, the cursor and the sheets of a window on Windows. The first responder of a window is the
//! window that holds the keyboard focus inside it, as the facts of the window read it: an out-of-context WinEvent hook of
//! EVENT_OBJECT_FOCUS of every process, which the message loop of the UI thread delivers, calls the change of the observation of the
//! window whose descendant took the focus, also a window of the browser process of a WebView2. Windows attaches no sheet to a window
//! and sets no cursor for a virtual key window, so their observations hold the change and never call it, and the facts report both as
//! null.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use ::windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_FOCUS, GA_ROOT, GetAncestor, IsWindow, WINEVENT_OUTOFCONTEXT,
};

use crate::platform::Handle;

/// The kinds of observation.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Responder,
    Cursor,
    Sheet,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Responder => "first responder",
            Kind::Cursor => "cursor",
            Kind::Sheet => "sheet",
        }
    }
}

/// An observation of a window. hook is the WinEvent hook of a responder observation. Only the latest observation of a kind of a window
/// calls its change.
struct Observation {
    kind: Kind,
    window: Handle,
    changed: Box<dyn Fn()>,
    hook: Option<HWINEVENTHOOK>,
}

thread_local! {
    /// The observations of the UI thread that have not ended, by their address, and the latest observation of each kind of each window.
    static OBSERVATIONS: RefCell<HashMap<Handle, Rc<Observation>>> = RefCell::default();
    static LATEST: RefCell<HashMap<(Kind, Handle), Rc<Observation>>> = RefCell::default();
}

/// Starts an observation of kind of window and returns it; an existing observation of the same kind of the window stops calling back,
/// and its owner still ends it. Call it on the UI thread, whose message loop delivers the changes.
pub fn observe(kind: Kind, window: Handle, changed: Box<dyn Fn()>) -> Result<Handle, String> {
    if !unsafe { IsWindow(Some(HWND(window as *mut c_void))) }.as_bool() {
        return Err(format!(
            "the {} of the window {window:#x} cannot be observed: the window is gone",
            kind.name()
        ));
    }
    let hook = match kind {
        Kind::Responder => Some(focus_hook().map_err(|e| {
            format!(
                "the {} of the window {window:#x} cannot be observed: {e}",
                kind.name()
            )
        })?),
        Kind::Cursor | Kind::Sheet => None,
    };
    let made = Rc::new(Observation {
        kind,
        window,
        changed,
        hook,
    });
    let address = Rc::as_ptr(&made) as Handle;
    // An earlier observation of the kind of the window stays until its owner ends it and calls its change no more.
    LATEST.with(|latest| latest.borrow_mut().insert((kind, window), made.clone()));
    OBSERVATIONS.with(|observations| observations.borrow_mut().insert(address, made));
    Ok(address)
}

/// Ends an observation once: its hook is removed, so its change is not called again. It does not use the window.
pub fn end(observation: Handle) {
    let Some(ended) =
        OBSERVATIONS.with(|observations| observations.borrow_mut().remove(&observation))
    else {
        return;
    };
    LATEST.with(|latest| {
        let mut latest = latest.borrow_mut();
        if latest
            .get(&(ended.kind, ended.window))
            .is_some_and(|known| Rc::ptr_eq(known, &ended))
        {
            latest.remove(&(ended.kind, ended.window));
        }
    });
    if let Some(hook) = ended.hook {
        // The unhook of a hook that this observation installed fails only for a hook that is gone, which calls nothing more.
        let _unhooked = unsafe { UnhookWinEvent(hook) };
    }
}

/// Installs the hook of the focus changes of every process, which the message loop of the calling thread delivers.
fn focus_hook() -> Result<HWINEVENTHOOK, String> {
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_FOCUS,
            None,
            Some(focus_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if hook.is_invalid() {
        return Err(format!(
            "SetWinEventHook(EVENT_OBJECT_FOCUS): {}",
            ::windows::core::Error::from_thread()
        ));
    }
    Ok(hook)
}

/// Calls the change of the latest responder observation of the window whose descendant window took the focus.
pub(super) fn focus_moved(hook: HWINEVENTHOOK, focused: HWND) {
    if focused.is_invalid() {
        return;
    }
    let root = unsafe { GetAncestor(focused, GA_ROOT) }.0 as Handle;
    let latest = LATEST.with(|latest| latest.borrow().get(&(Kind::Responder, root)).cloned());
    // Each observation has a hook of its own, so only the hook of the latest observation of the window calls its change.
    if let Some(latest) = latest
        && latest.hook == Some(hook)
    {
        (latest.changed)();
    }
}

unsafe extern "system" fn focus_changed(
    hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    focus_moved(hook, window);
}

#[cfg(test)]
#[path = "observation_test.rs"]
mod tests;
