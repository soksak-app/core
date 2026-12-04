//! The presentation waits of the main page of a window on Windows. The platform has no layout transaction, because `begin_layout`
//! refuses each one, so no transaction ends.

use std::cell::RefCell;
use std::collections::HashMap;

use ::windows::core::{HSTRING, PCWSTR};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;

use super::ui_thread::error;
use super::webview::{View, main_view};
use crate::framework::PlatformWebview;
use crate::platform::Handle;

/// Has nothing to watch: the platform has no layout transaction.
pub fn watch_layout_ends() -> Result<(), String> {
    Ok(())
}

/// The expression that asks the page for the start of its second animation frame after the call. The rendering update of the first
/// frame shows the state of the document at the call; the second frame starts at the display refresh after the compositor took that
/// update, so its start is the judgement that the window presented the update, by the frames that the display of the window delivered
/// and at any refresh rate. A page whose window shows nothing, minimized or hidden, runs no animation frame, so the wait ends when it
/// shows again.
const FRAMES: &str = r#"{"expression":"new Promise((presented) => requestAnimationFrame(() => requestAnimationFrame(() => presented())))","awaitPromise":true}"#;

/// Calls done on the UI thread after the page of view presented the rendering update that shows the state of its document at the call,
/// or with the failure of the wait, such as the navigation that replaced the document.
fn presentation_wait(view: &View, done: Box<dyn FnOnce(Result<(), String>)>) -> Result<(), String> {
    let core = unsafe { view.controller.CoreWebView2() }.map_err(|e| error("web view", e))?;
    let done = RefCell::new(Some(done));
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _value| {
            // WebView2 completes a call once; a second completion finds no function.
            if let Some(done) = done.borrow_mut().take() {
                done(result.map_err(|e| format!("presentation wait: {e}")));
            }
            Ok(())
        }));
    let method = HSTRING::from("Runtime.evaluate");
    let params = HSTRING::from(FRAMES);
    unsafe {
        core.CallDevToolsProtocolMethod(PCWSTR(method.as_ptr()), PCWSTR(params.as_ptr()), &handler)
    }
    .map_err(|e| error("presentation wait", e))
}

/// Calls done on the UI thread after the main page view presented the rendering update that shows its document at the call. done takes
/// no failure, so a failed wait writes its failure to the application log and calls done, because the caller waits for the readiness of
/// the page and a wait that ended without a presentation is the end of that readiness. Call it on the UI thread.
pub fn after_presentation(view: &PlatformWebview, done: Box<dyn Fn()>) -> Result<(), String> {
    let main =
        main_view(super::webview::id(view)?).map_err(|e| format!("native presentation: {e}"))?;
    presentation_wait(
        &main,
        Box::new(move |result| {
            if let Err(failure) = result {
                crate::application_log::log_error("native presentation", failure);
            }
            done();
        }),
    )
}

/// Calls done on the UI thread after the main page of window presented the rendering update that shows the drawing of the preparation
/// ticket, or with the failure of the wait. The page draws a preparation before it asks for its presentation, so the rendering update
/// after the call shows the drawing, and the wait is the presentation wait of the main page. Call it on the UI thread.
pub fn after_drawn(
    window: Handle,
    _ticket: u64,
    done: Box<dyn Fn(Result<(), String>)>,
) -> Result<(), String> {
    let main = super::webview::view_of(window).map_err(|e| format!("drawing presentation: {e}"))?;
    presentation_wait(&main, Box::new(done))
}

/// The presentation of the main page of a window that main_presentation made: its wait is the presentation wait of the main web view of
/// the window at the time that the wait runs.
struct Presentation {
    _window: Handle,
}

thread_local! {
    /// Each presentation until the settled wait that takes it releases it, because its owner holds only its address.
    static PRESENTATIONS: RefCell<HashMap<Handle, Box<Presentation>>> = RefCell::default();
}

/// Makes the presentation of the main page view, which the caller owns until it passes it to after_settled. Call it on the UI thread.
pub fn main_presentation(view: &PlatformWebview) -> Result<Handle, String> {
    let main =
        main_view(super::webview::id(view)?).map_err(|e| format!("native presentation: {e}"))?;
    let made = Box::new(Presentation {
        _window: main.window.0 as Handle,
    });
    let address = &raw const *made as Handle;
    PRESENTATIONS.with(|presentations| presentations.borrow_mut().insert(address, made));
    Ok(address)
}

/// Takes the presentation present, which main_presentation made, and releases it: the platform has no settled wait yet.
pub fn after_settled(
    _window: Handle,
    present: Handle,
    _done: Box<dyn Fn(Result<f64, String>)>,
) -> Result<(), String> {
    PRESENTATIONS.with(|presentations| presentations.borrow_mut().remove(&present));
    Err("native presentation is not implemented on windows".into())
}

#[cfg(test)]
pub(super) fn holds_presentation(present: Handle) -> bool {
    PRESENTATIONS.with(|presentations| presentations.borrow().contains_key(&present))
}

#[cfg(test)]
#[path = "layout_test.rs"]
mod tests;
