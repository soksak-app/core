//! The drawing notice of the main page on Windows (docs/spec/native-surfaces.md#drawing-presentation). WebView2 has no script message
//! handler of WebKit, so the page posts the notice as the web message {surfaceDrawn: ticket} from the animation frame of the rendering
//! update that shows the drawing of the preparation ticket (postDrawingNotice of packages/workbench/host-calls.js), and the platform
//! receives it from the WebMessageReceived of the main web view. The wait of a ticket ends at the presentation of the main page that
//! follows its notice. The frameworks receive the same message, which is a JSON object and no text, so the text channel of their host
//! calls does not take it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::Com::CoTaskMemFree;
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::WM_DESTROY;
use ::windows::core::PWSTR;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use webview2_com::WebMessageReceivedEventHandler;

use super::ui_thread::error;
use crate::platform::Handle;

/// The function that a drawing wait answers.
pub(super) type Drawn = Box<dyn FnOnce(Result<(), String>)>;

/// The drawing notices of one main web view: the tickets whose notice arrived before their wait, and the waits of the tickets whose
/// notice has not arrived.
#[derive(Default)]
pub(super) struct Notices {
    drawn: RefCell<HashSet<u64>>,
    waits: RefCell<HashMap<u64, Vec<Drawn>>>,
}

/// The identifier of the subclass procedure that ends the drawing waits of a window at its destruction.
const SUBCLASS: usize = 0x736f_6b6e;

/// The ticket of the drawing notice that the JSON of a web message names, or None for a message of another kind, which belongs to the
/// framework. A notice whose surfaceDrawn is no whole number from 0, such as null, which the page writes for NaN and Infinity, is
/// refused with the message (docs/spec/hosts.md#rules).
pub(super) fn drawn_ticket(message: &str) -> Option<Result<u64, String>> {
    let ticket = serde_json::from_str::<serde_json::Value>(message)
        // default: a message that is no JSON is a message of the framework, which names no ticket.
        .ok()?
        .get("surfaceDrawn")?
        .as_u64();
    Some(ticket.ok_or_else(|| {
        format!("the drawing notice {message} names no whole number from 0 as its ticket")
    }))
}

/// Subscribes to the web messages of the main web view core of window, which WebView2 raises on the UI thread, and ends the drawing
/// waits of window at its destruction. The subscription ends with the web view.
pub(super) fn watch(window: HWND, core: &ICoreWebView2) -> Result<(), String> {
    let key = window.0 as Handle;
    let messages = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut text = PWSTR::null();
        unsafe { args.WebMessageAsJson(&mut text) }?;
        let message = unsafe { text.to_string() };
        unsafe { CoTaskMemFree(Some(text.0.cast_const().cast())) };
        // silent: a web message that is no drawing notice belongs to the framework, which receives it through its own subscription.
        match message.ok().as_deref().and_then(drawn_ticket) {
            Some(Ok(ticket)) => notice_drawn(key, ticket),
            Some(Err(refusal)) => super::application_log::log_error(
                "drawing notice",
                format!("window {key:#x}: {refusal}"),
            ),
            None => {}
        }
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { core.add_WebMessageReceived(&messages, &mut token) }
        .map_err(|e| error("main webview messages", e))?;
    if !unsafe { SetWindowSubclass(window, Some(destroyed), SUBCLASS, 0) }.as_bool() {
        return Err(format!(
            "the window {key:#x} was not subclassed for its drawing waits"
        ));
    }
    Ok(())
}

/// Records the drawing notice of ticket of the main page of window, marks the open layout transaction of ticket (layout.rs) and
/// starts the presentation waits of the ticket that wait for it.
pub(super) fn notice_drawn(window: Handle, ticket: u64) {
    super::layout::drawn_noticed(window, ticket);
    let Ok(view) = super::webview::view_of(window) else {
        return super::application_log::log_error(
            "drawing presentation",
            format!("a drawing notice of the window {window:#x} arrived without its main web view"),
        );
    };
    let waiting = view.notices.waits.borrow_mut().remove(&ticket);
    match waiting {
        Some(waiting) => {
            for done in waiting {
                present(&view, done);
            }
        }
        None => {
            view.notices.drawn.borrow_mut().insert(ticket);
        }
    }
}

/// Whether the drawing notice of ticket of the page of window arrived before a wait asked for it; false for a window without a web
/// view, which receives no notice.
pub(super) fn noticed(window: Handle, ticket: u64) -> bool {
    super::webview::view_of(window).is_ok_and(|view| view.notices.drawn.borrow().contains(&ticket))
}

/// Calls done after the presentation that follows the drawing notice of ticket of the main page of window, at once when the notice
/// arrived before. Call it on the UI thread.
pub(super) fn after_drawn(window: Handle, ticket: u64, done: Drawn) -> Result<(), String> {
    let view = super::webview::view_of(window).map_err(|e| format!("drawing presentation: {e}"))?;
    let noticed = view.notices.drawn.borrow().contains(&ticket);
    if noticed {
        // The notices of earlier tickets belong to presentations that the host no longer asks for.
        view.notices
            .drawn
            .borrow_mut()
            .retain(|earlier| *earlier > ticket);
        present(&view, done);
    } else {
        view.notices
            .waits
            .borrow_mut()
            .entry(ticket)
            .or_default()
            .push(done);
    }
    Ok(())
}

/// Waits for the presentation of the main page that follows a drawing notice.
fn present(view: &super::webview::View, done: Drawn) {
    // The wait answers done once: with the presentation, or with the failure that kept it from starting.
    let done = std::rc::Rc::new(RefCell::new(Some(done)));
    let answering = done.clone();
    let started = super::layout::presentation_wait(
        view,
        Box::new(move |result| {
            if let Some(done) = answering.borrow_mut().take() {
                done(result);
            }
        }),
    );
    if let Err(failure) = started
        && let Some(done) = done.borrow_mut().take()
    {
        done(Err(format!("drawing presentation: {failure}")));
    }
}

/// Ends the drawing waits of window with their failure.
pub(super) fn end_waits(window: Handle) {
    let Ok(view) = super::webview::view_of(window) else {
        return;
    };
    let waits = std::mem::take(&mut *view.notices.waits.borrow_mut());
    for done in waits.into_values().flatten() {
        done(Err("the window closed before the drawing presented".into()));
    }
}

/// The subclass procedure of a window with a main web view: its destruction ends its drawing waits and the subscription of its web
/// view to the processes of its environment (webview.rs).
unsafe extern "system" fn destroyed(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_DESTROY {
        end_waits(window.0 as Handle);
        super::webview::end_process_watch(window.0 as Handle);
        // The removal of a subclass that the system already removed fails, and the window leaves either way.
        let _removed = unsafe { RemoveWindowSubclass(window, Some(destroyed), SUBCLASS) };
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
#[path = "drawing_notice_test.rs"]
mod tests;
