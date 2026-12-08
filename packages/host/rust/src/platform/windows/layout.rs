//! The layout transactions of the windows and the presentation waits of the main page of a window on Windows
//! (docs/spec/native-surfaces.md#layout-transaction), with the rules of the native library of the other systems (surface_layout.c
//! on Linux). A window is its HWND. Each window owns its transaction: a preparation opens it or extends it in the turn of its
//! request, and waits for its end after the page posted the drawing notice of the open preparation; the waiting preparations start
//! in their order in the next turn of the message queue of the window, a message that the window posts to itself. A commit, a
//! cancel and the destruction of the window end the transaction. Windows has no document view and no surface host yet
//! (F1798-90-8-1, F1798-90-8-3), so no view joins a transaction, a commit ends its transaction at once, and no hold of the input of a
//! window stands that a press or a key down would end. Call every function on the UI thread, which owns the windows.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ERROR_NOT_FOUND, IDXGIFactory1, IDXGIOutput,
};
use ::windows::Win32::Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTONULL, MonitorFromWindow};
use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use ::windows::Win32::UI::WindowsAndMessaging::{
    IsWindow, IsWindowVisible, PostMessageW, RegisterWindowMessageW, WM_DESTROY,
};
use ::windows::core::{HSTRING, PCWSTR, w};
use webview2_com::CallDevToolsProtocolMethodCompletedHandler;

use super::events::monotonic_ns;
use super::ui_thread::{error, post};
use super::webview::{View, main_view};
use super::window::monitor_refresh_rate;
use crate::framework::PlatformWebview;
use crate::platform::Handle;

/// The identifier of the subclass procedure that starts the waiting preparations of a window and cancels its transaction at its
/// destruction.
const SUBCLASS: usize = 0x736f_6b6c;

/// The commit paths of the trace (LayoutRecord::commit_path) that the transactions of Windows take.
const COMMIT_PRESENT: &str = "present";
const COMMIT_CANCEL: &str = "cancel";

/// A preparation of a window that waits to start, and its answer.
struct Request {
    ticket: u64,
    ready: Box<dyn Fn(bool)>,
}

/// The open layout transaction of one window: its preparation, whether the page posted the drawing notice of that preparation, the
/// preparations of the window that wait for the end of the transaction, and the earlier preparations that the transaction took
/// over, whose changes its commit ends too.
struct Transaction {
    preparation: u64,
    presenting: bool,
    waiting: Vec<Request>,
    carried: Vec<u64>,
}

thread_local! {
    /// The open transaction of each window.
    static LAYOUTS: RefCell<HashMap<Handle, Transaction>> = RefCell::default();
    /// The preparations of each window whose transaction ended and that start in the next turn of the message queue of the window,
    /// in their order; a window is present from the post of its start message until that message runs.
    static STARTING: RefCell<HashMap<Handle, Vec<Request>>> = RefCell::default();
    /// The functions of the observer that observe_layout registered: the start and the end of each transaction.
    static OBSERVER: RefCell<Option<(LayoutReport, LayoutReport)>> = RefCell::default();
    /// The function that receives the window of each ended transaction for the waits of the host, beside the observer.
    static ENDED: RefCell<Option<EndedWatch>> = RefCell::default();
}

/// A function that receives the window of a layout transaction.
type LayoutReport = Rc<dyn Fn(Handle) + Send + Sync>;

/// The function that receives the window of each ended transaction for the waits of the host.
type EndedWatch = Box<dyn Fn(Handle) + Send + Sync>;

fn hwnd(window: Handle) -> HWND {
    HWND(window as *mut _)
}

/// The message that a window posts to itself to start its waiting preparations in the next turn of its message queue. The message
/// is registered, so no message of the framework that owns the window has its number.
fn start_message() -> Result<u32, String> {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    if let Some(message) = MESSAGE.get() {
        return Ok(*message);
    }
    let message = unsafe { RegisterWindowMessageW(w!("soksak-layout-start")) };
    if message == 0 {
        return Err(error(
            "layout start message",
            ::windows::core::Error::from_thread(),
        ));
    }
    Ok(*MESSAGE.get_or_init(|| message))
}

/// Calls started on the UI thread with the window when a preparation of a window starts and ended when the transaction of the
/// window ends, in place of the earlier observer.
pub fn observe_layout(
    started: Box<dyn Fn(Handle) + Send + Sync>,
    ended: Box<dyn Fn(Handle) + Send + Sync>,
) {
    OBSERVER.with(|observer| *observer.borrow_mut() = Some((started.into(), ended.into())));
}

/// The function of the observer that report chooses, cloned so that it runs after the observer is released.
fn observed(
    report: impl FnOnce(&(LayoutReport, LayoutReport)) -> &LayoutReport,
) -> Option<LayoutReport> {
    OBSERVER.with(|observer| {
        observer
            .borrow()
            .as_ref()
            .map(|reports| Rc::clone(report(reports)))
    })
}

/// Calls ended on the UI thread with the window each time a layout transaction of a window ends, beside the observer of
/// observe_layout. Call it once.
pub fn watch_layout_ends(ended: Box<dyn Fn(Handle) + Send + Sync>) -> Result<(), String> {
    ENDED.with(|watch| {
        let mut watch = watch.borrow_mut();
        if watch.is_some() {
            return Err("the ends of the layout transactions are already watched".to_string());
        }
        *watch = Some(ended);
        Ok(())
    })
}

/// Starts the preparation ticket of window and passes to ready whether it started: at once when the window has no transaction or
/// the commit of its transaction has not begun, or after the end of the transaction when the page posted the drawing notice of the
/// open preparation. A window that is no window is refused with an error.
pub fn begin_layout(window: Handle, ticket: u64, ready: Box<dyn Fn(bool)>) -> Result<(), String> {
    start_message()?;
    // Each call subclasses the window again, which keeps the one subclass of SUBCLASS.
    if !unsafe { SetWindowSubclass(hwnd(window), Some(subclass), SUBCLASS, 0) }.as_bool() {
        return Err(format!(
            "the window {window:#x} was not subclassed for its layout transactions"
        ));
    }
    let request = Request { ticket, ready };
    let request = STARTING.with(|starting| match starting.borrow_mut().get_mut(&window) {
        Some(queued) => {
            queued.push(request);
            None
        }
        None => Some(request),
    });
    if let Some(request) = request {
        begin_request(window, request);
    }
    Ok(())
}

fn begin_request(window: Handle, request: Request) {
    let started = LAYOUTS.with(|layouts| {
        let mut layouts = layouts.borrow_mut();
        let Some(layout) = layouts.get_mut(&window) else {
            return Some(request);
        };
        if !layout.presenting {
            return Some(request);
        }
        layout.waiting.push(request);
        None
    });
    if let Some(request) = started {
        start_layout(window, request);
    }
}

fn start_layout(window: Handle, request: Request) {
    let presenting = super::drawing_notice::noticed(window, request.ticket);
    LAYOUTS.with(|layouts| {
        let mut layouts = layouts.borrow_mut();
        let layout = layouts.entry(window).or_insert_with(|| Transaction {
            preparation: 0,
            presenting: false,
            waiting: Vec::new(),
            carried: Vec::new(),
        });
        if layout.preparation != 0 && layout.preparation != request.ticket {
            layout.carried.push(layout.preparation);
        }
        layout.preparation = request.ticket;
        layout.presenting = presenting;
    });
    #[cfg(feature = "diagnostics")]
    trace::begun(request.ticket);
    if let Some(started) = observed(|(started, _)| started) {
        started(window);
    }
    (request.ready)(true);
}

/// Records the drawing notice of ticket of the main page of window: when ticket is the open preparation, its drawing is in the
/// document, so a later preparation of the window waits for the end of the transaction instead of taking it over.
pub(super) fn drawn_noticed(window: Handle, ticket: u64) {
    LAYOUTS.with(|layouts| {
        if let Some(layout) = layouts.borrow_mut().get_mut(&window)
            && layout.preparation == ticket
        {
            layout.presenting = true;
        }
    });
}

/// Ends the open transaction of window through path: the trace records the path, the function of watch_layout_ends learns of the
/// end, and the preparations of the window that waited for it start in the next turn.
#[cfg_attr(not(feature = "diagnostics"), allow(unused_variables))]
fn finish(window: Handle, path: &'static str) {
    let Some(mut layout) = LAYOUTS.with(|layouts| layouts.borrow_mut().remove(&window)) else {
        return;
    };
    layout.carried.push(layout.preparation);
    #[cfg(feature = "diagnostics")]
    trace::committed(&layout.carried, path);
    if let Some(ended) = observed(|(_, ended)| ended) {
        ended(window);
    }
    ENDED.with(|watch| {
        // silent: a transaction that ends before the host watched the ends has no wait of the host to end.
        if let Some(ended) = watch.borrow().as_ref() {
            ended(window);
        }
    });
    start_waiting(window, layout.waiting);
    settle_window(window);
}

/// Queues requests to start in the next turn of the message queue of window, behind the preparations that already wait for it.
fn start_waiting(window: Handle, requests: Vec<Request>) {
    if requests.is_empty() {
        return;
    }
    let scheduled = STARTING.with(|starting| {
        let mut starting = starting.borrow_mut();
        let scheduled = starting.contains_key(&window);
        starting.entry(window).or_default().extend(requests);
        scheduled
    });
    if scheduled {
        return;
    }
    let posted = start_message().and_then(|message| {
        unsafe { PostMessageW(Some(hwnd(window)), message, WPARAM(0), LPARAM(0)) }
            .map_err(|e| error("layout start message", e))
    });
    if let Err(failure) = posted {
        // A preparation that cannot start in a later turn is refused, as a cancel refuses it.
        crate::application_log::log_error("surface layout", failure);
        let refused = STARTING.with(|starting| starting.borrow_mut().remove(&window));
        for request in refused.into_iter().flatten() {
            (request.ready)(false);
        }
    }
}

/// Starts the preparations of window that waited for the end of its transaction, in the turn after that end.
fn start_queued(window: Handle) {
    let next = STARTING.with(|starting| starting.borrow_mut().remove(&window));
    for request in next.into_iter().flatten() {
        begin_request(window, request);
    }
    settle_window(window);
}

/// Refuses the preparations of window that wait for the next turn and those that wait for the end of its transaction; with
/// Some(ticket), only the ones of ticket.
fn refuse(window: Handle, ticket: Option<u64>) {
    let named = |request: &Request| ticket.is_none_or(|ticket| request.ticket == ticket);
    let mut refused = Vec::new();
    STARTING.with(|starting| {
        if let Some(queued) = starting.borrow_mut().get_mut(&window) {
            refused.extend(queued.extract_if(.., |request| named(request)));
        }
    });
    LAYOUTS.with(|layouts| {
        if let Some(layout) = layouts.borrow_mut().get_mut(&window) {
            refused.extend(layout.waiting.extract_if(.., |request| named(request)));
        }
    });
    for request in refused {
        (request.ready)(false);
    }
}

/// Commits the transaction of window when ticket is its preparation and returns whether it did. No view joins a transaction on
/// Windows, so the commit ends the transaction at once.
pub fn commit_layout(window: Handle, ticket: u64) -> bool {
    let open = LAYOUTS.with(|layouts| {
        layouts
            .borrow()
            .get(&window)
            .is_some_and(|layout| layout.preparation == ticket)
    });
    if open {
        finish(window, COMMIT_PRESENT);
    }
    open
}

/// Cancels the transaction of window and refuses its waiting preparations. A window without a transaction has nothing to cancel.
pub fn cancel_layout(window: Handle) {
    refuse(window, None);
    finish(window, COMMIT_CANCEL);
}

/// Cancels only the waiting or open preparation ticket of window.
pub fn cancel_layout_ticket(window: Handle, ticket: u64) {
    refuse(window, Some(ticket));
    let open = LAYOUTS.with(|layouts| {
        layouts
            .borrow()
            .get(&window)
            .is_some_and(|layout| layout.preparation == ticket)
    });
    if open {
        finish(window, COMMIT_CANCEL);
    }
}

/// Joins view to the open transaction of window with ticket. It is None when no transaction of ticket is open, as on the other
/// systems; a view of an open transaction is refused, because Windows has no document view whose presentation the commit waits for
/// (F1798-90-8-3).
pub fn join_view(
    window: Handle,
    ticket: u64,
    _view: Handle,
    _presented: Box<dyn FnOnce() + Send>,
    _ended: Box<dyn FnOnce(&str) + Send>,
) -> Result<Option<crate::platform::ViewAbandon>, String> {
    let open = LAYOUTS.with(|layouts| {
        layouts
            .borrow()
            .get(&window)
            .is_some_and(|layout| layout.preparation == ticket)
    });
    if !open {
        return Ok(None);
    }
    Err("view presentation wait is not implemented on windows".into())
}

/// The subclass procedure of a window with a layout state: the start message starts its waiting preparations, and its destruction
/// cancels its transaction and refuses its waiting preparations, so a window that closes leaves no transaction behind.
unsafe extern "system" fn subclass(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if start_message().is_ok_and(|start| start == message) {
        start_queued(window.0 as Handle);
        return LRESULT(0);
    }
    if message == WM_DESTROY {
        cancel_layout(window.0 as Handle);
        // The removal of a subclass that the system already removed fails, and the window leaves either way.
        let _removed = unsafe { RemoveWindowSubclass(window, Some(subclass), SUBCLASS) };
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// The settle state of the layout transactions as JSON (docs/spec/endpoint.md): Windows holds no change of the screen for all
/// windows, each open transaction with its window, its preparation and its waiting preparations, and each settled wait that has not
/// answered with its window, its stage and the time (ms) since its request.
#[cfg(feature = "diagnostics")]
pub fn settle_state() -> String {
    let layouts: Vec<serde_json::Value> = LAYOUTS.with(|layouts| {
        layouts
            .borrow()
            .iter()
            .map(|(window, layout)| {
                serde_json::json!({
                    "window": window,
                    "ticket": layout.preparation,
                    "committing": false,
                    "joins": 0,
                    "unresolved": 0,
                    "waiting": layout.waiting.len(),
                })
            })
            .collect()
    });
    let now = layout_clock();
    let waits: Vec<serde_json::Value> = SETTLING.with(|settling| {
        settling
            .borrow()
            .iter()
            .map(|wait| {
                serde_json::json!({"window": wait.window, "stage": wait.stage.get(), "ms": now - wait.started})
            })
            .collect()
    });
    serde_json::json!({"holdOpen": false, "layouts": layouts, "waits": waits}).to_string()
}

/// The layout trace: the record of each transaction while a trace runs, in the order of its first value. The times are ms on the
/// clock of the capture (monotonic_ns). Windows holds no Core Animation transaction and observes no paint after a commit, so open
/// at commit is 0 and flushed, displayed and refreshed are NaN.
#[cfg(feature = "diagnostics")]
mod trace {
    use std::cell::{Cell, RefCell};

    use crate::platform::LayoutRecord;

    thread_local! {
        static TRACE: RefCell<Option<Vec<LayoutRecord>>> = RefCell::default();
        /// The preparation that started last, which a presentation check of the main page belongs to.
        static LAST_PREPARATION: Cell<u64> = Cell::default();
    }

    /// The time of the clock of the capture in ms, or NaN with the failure written to the application log.
    fn now() -> f64 {
        match super::super::events::monotonic_ns() {
            Ok(now) => now as f64 / 1e6,
            Err(failure) => {
                crate::application_log::log_error("surface layout trace", failure);
                f64::NAN
            }
        }
    }

    fn record(ticket: u64, change: impl FnOnce(&mut LayoutRecord)) {
        TRACE.with(|trace| {
            let mut trace = trace.borrow_mut();
            let Some(records) = trace.as_mut() else {
                return;
            };
            let at = match records.iter().rposition(|record| record.ticket == ticket) {
                Some(at) => at,
                None => {
                    records.push(LayoutRecord {
                        ticket,
                        begun: f64::NAN,
                        requested: f64::NAN,
                        presented: f64::NAN,
                        committed: f64::NAN,
                        commit_path: None,
                        open_at_commit: f64::NAN,
                        flushed: f64::NAN,
                        displayed: f64::NAN,
                        refreshed: f64::NAN,
                    });
                    records.len() - 1
                }
            };
            change(&mut records[at]);
        });
    }

    pub(super) fn begun(ticket: u64) {
        LAST_PREPARATION.set(ticket);
        record(ticket, |record| record.begun = now());
    }

    /// Records the request of a presentation check under the preparation that started last and returns that preparation.
    pub(super) fn requested() -> u64 {
        let ticket = LAST_PREPARATION.get();
        record(ticket, |record| record.requested = now());
        ticket
    }

    /// Records the presentation of ticket; when a transaction checks the presentation several times, the last check is kept.
    pub(super) fn presented(ticket: u64) {
        record(ticket, |record| record.presented = now());
    }

    pub(super) fn committed(tickets: &[u64], path: &'static str) {
        if TRACE.with(|trace| trace.borrow().is_none()) {
            return;
        }
        let at = now();
        for ticket in tickets {
            record(*ticket, |record| {
                record.committed = at;
                record.commit_path = Some(path);
                record.open_at_commit = 0.0;
            });
        }
    }

    pub(super) fn start() {
        TRACE.with(|trace| *trace.borrow_mut() = Some(Vec::new()));
    }

    pub(super) fn stop() -> Vec<LayoutRecord> {
        TRACE
            .with(|trace| trace.borrow_mut().take())
            // default: a stop without a running trace has recorded no transaction, as on the other systems.
            .unwrap_or_default()
    }
}

/// Starts to record the times of the layout transactions.
#[cfg(feature = "diagnostics")]
pub fn layout_trace_start() {
    trace::start();
}

/// Stops the record and returns the record of each transaction.
#[cfg(feature = "diagnostics")]
pub fn layout_trace_stop() -> Vec<crate::platform::LayoutRecord> {
    trace::stop()
}

/// The expression that asks the page for the start of its second animation frame after the call. The rendering update of the first
/// frame shows the state of the document at the call; the second frame starts at the display refresh after the compositor took that
/// update, so its start is the judgement that the window presented the update, by the frames that the display of the window delivered
/// and at any refresh rate. A page whose window shows nothing, minimized or hidden, runs no animation frame, so the wait ends when it
/// shows again.
const FRAMES: &str = r#"{"expression":"new Promise((presented) => requestAnimationFrame(() => requestAnimationFrame(() => presented())))","awaitPromise":true}"#;

/// Calls done on the UI thread after the page of view presented the rendering update that shows the state of its document at the call,
/// or with the failure of the wait, such as the navigation that replaced the document.
pub(super) fn presentation_wait(
    view: &View,
    done: Box<dyn FnOnce(Result<(), String>)>,
) -> Result<(), String> {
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
/// the page and a wait that ended without a presentation is the end of that readiness. The trace records the request and the
/// presentation under the preparation that started last. Call it on the UI thread.
pub fn after_presentation(view: &PlatformWebview, done: Box<dyn Fn()>) -> Result<(), String> {
    let main =
        main_view(super::webview::id(view)?).map_err(|e| format!("native presentation: {e}"))?;
    #[cfg(feature = "diagnostics")]
    let ticket = trace::requested();
    presentation_wait(
        &main,
        Box::new(move |result| {
            if let Err(failure) = &result {
                super::application_log::log_error("native presentation", failure);
            }
            #[cfg(feature = "diagnostics")]
            if result.is_ok() {
                trace::presented(ticket);
            }
            done();
        }),
    )
}

/// Calls done on the UI thread after the main page of window presented the rendering update that shows the drawing of the preparation
/// ticket, or with the failure of the wait: the presentation that follows the drawing notice of the ticket, which the page posts as a web
/// message (drawing_notice.rs). A window that closes first ends the wait with its failure. The trace records the presentation of
/// ticket. Call it on the UI thread.
pub fn after_drawn(
    window: Handle,
    ticket: u64,
    done: Box<dyn Fn(Result<(), String>)>,
) -> Result<(), String> {
    super::drawing_notice::after_drawn(
        window,
        ticket,
        Box::new(move |result| {
            #[cfg(feature = "diagnostics")]
            if result.is_ok() {
                trace::presented(ticket);
            }
            done(result);
        }),
    )
}

/// The presentation that main_presentation or function_presentation made: the presentation wait of the main web view of its window
/// at the time that the wait runs, or the function of a window without a main web view.
enum Presentation {
    Main(Handle),
    Function(crate::platform::Present),
}

thread_local! {
    /// Each presentation until the settled wait that takes it releases it, because its owner holds only its address.
    static PRESENTATIONS: RefCell<HashMap<Handle, Box<Presentation>>> = RefCell::default();
    /// Every settled wait that has not answered, in the order of the requests.
    static SETTLING: RefCell<Vec<Rc<SettledWait>>> = RefCell::default();
    /// Whether the next settled wait fails with the injected failure.
    static INJECTED: Cell<bool> = const { Cell::new(false) };
}

/// Holds made until a settled wait takes it and returns its address.
fn keep_presentation(made: Box<Presentation>) -> Handle {
    let address = &raw const *made as Handle;
    PRESENTATIONS.with(|presentations| presentations.borrow_mut().insert(address, made));
    address
}

/// Makes the presentation of the main page view, which the caller owns until it passes it to after_settled. Call it on the UI thread.
pub fn main_presentation(view: &PlatformWebview) -> Result<Handle, String> {
    let main =
        main_view(super::webview::id(view)?).map_err(|e| format!("native presentation: {e}"))?;
    Ok(keep_presentation(Box::new(Presentation::Main(
        main.window.0 as Handle,
    ))))
}

/// Makes the presentation of a window without a main web view: the settled wait calls present on the UI thread each time that it asks
/// for the presentation, and present answers once through its argument or returns its failure. The caller owns the presentation until
/// it passes it to after_settled.
pub fn function_presentation(present: crate::platform::Present) -> Result<Handle, String> {
    Ok(keep_presentation(Box::new(Presentation::Function(present))))
}

/// The stages of a settled wait, which the settle state names: the wait for the end of the transaction of the window, for the
/// presentation, and for the reveal of a window that waits for the first load of its main page.
const SETTLE_TRANSACTION: &str = "transaction";
const SETTLE_PRESENTATION: &str = "presentation";
const SETTLE_REVEAL: &str = "reveal";

/// A settled wait from its request to its answer.
struct SettledWait {
    window: Handle,
    present: Box<Presentation>,
    done: Box<dyn Fn(Result<f64, String>)>,
    stage: Cell<&'static str>,
    /// The time of the request on the clock of the capture, which only the settle state of a diagnostic build reads.
    #[cfg(feature = "diagnostics")]
    started: f64,
}

/// The time (ms) on the clock of the capture, NaN when the clock cannot be read.
fn layout_clock() -> f64 {
    match super::events::monotonic_ns() {
        Ok(now) => now as f64 / 1e6,
        Err(failure) => {
            crate::application_log::log_error("surface layout trace", failure);
            f64::NAN
        }
    }
}

/// Makes the next settled wait fail with the injected failure of the presentation, for the checks of that failure. Call it on the UI
/// thread.
pub fn inject_settled_failure() {
    INJECTED.with(|injected| injected.set(true));
}

/// Takes the presentation present and calls done on the UI thread after the window settled and the presentation showed it: the wait
/// waits while the window has an open transaction or preparations that wait for the next turn, asks the presentation, starts again
/// when a transaction opened meanwhile, and waits for the reveal of a window whose reveal waits for the first load of its main page,
/// because a cloaked window shows nothing. The answer is the time of the clock of the capture (ms) at the end of the presentation: the
/// second animation frame of the page starts at the display refresh after the compositor took the update that the presentation asked
/// for (FRAMES), so its answer is the judgement that the screen shows the content. Windows creates no modal web view yet (F1798-90-8-8),
/// so the wait waits for none. Call it on the UI thread.
pub fn after_settled(
    window: Handle,
    present: Handle,
    done: Box<dyn Fn(Result<f64, String>)>,
) -> Result<(), String> {
    let made = PRESENTATIONS.with(|presentations| presentations.borrow_mut().remove(&present));
    let injected = INJECTED.with(|injected| injected.replace(false));
    let made = match made {
        _ if injected => Err("injected native presentation failure"),
        None => Err("the settled wait has no presentation"),
        // SAFETY: IsWindow reads whether the handle names a window, of any thread.
        Some(_) if !unsafe { IsWindow(Some(hwnd(window))) }.as_bool() => {
            Err("the settled wait has no window")
        }
        Some(made) => Ok(made),
    };
    let made = match made {
        Ok(made) => made,
        Err(failure) => {
            done(Err(failure.into()));
            return Ok(());
        }
    };
    let wait = Rc::new(SettledWait {
        window,
        present: made,
        done,
        stage: Cell::new(SETTLE_TRANSACTION),
        #[cfg(feature = "diagnostics")]
        started: layout_clock(),
    });
    SETTLING.with(|settling| settling.borrow_mut().push(wait.clone()));
    settle(&wait);
    Ok(())
}

/// Whether window has no open transaction and no preparation that waits for the next turn.
fn layout_idle(window: Handle) -> bool {
    !LAYOUTS.with(|layouts| layouts.borrow().contains_key(&window))
        && !STARTING.with(|starting| starting.borrow().contains_key(&window))
}

/// Runs the wait from its first stage: it waits for the end of the transactions of the window, which settle_window resumes, or asks
/// the presentation.
fn settle(wait: &Rc<SettledWait>) {
    if !layout_idle(wait.window) {
        wait.stage.set(SETTLE_TRANSACTION);
        return;
    }
    wait.stage.set(SETTLE_PRESENTATION);
    let answered = Cell::new(false);
    let waiting = wait.clone();
    let answer_once: Rc<dyn Fn(Result<(), String>)> = Rc::new(move |result| {
        if !answered.replace(true) {
            presented(&waiting, result);
        }
    });
    let started = match &*wait.present {
        // The answer of the function is not Send, so it comes on the UI thread, within the call or in a later step.
        Presentation::Function(present) => {
            let answer = answer_once.clone();
            present(Box::new(move |result| answer(result)))
        }
        Presentation::Main(window) => super::webview::view_of(*window).and_then(|view| {
            let answer = answer_once.clone();
            presentation_wait(
                &view,
                Box::new(move |result| {
                    answer(result.map_err(|e| format!("native presentation: {e}")))
                }),
            )
            .map_err(|e| format!("native presentation: {e}"))
        }),
    };
    if let Err(failure) = started {
        answer_once(Err(failure));
    }
}

/// Goes on after the presentation: a failure ends the wait, a transaction that opened meanwhile is settled first and the presentation
/// asked again, and a reveal that waits is waited for.
fn presented(wait: &Rc<SettledWait>, result: Result<(), String>) {
    if let Err(failure) = result {
        return answer(wait, Err(failure));
    }
    if !layout_idle(wait.window) {
        wait.stage.set(SETTLE_TRANSACTION);
        return;
    }
    wait.stage.set(SETTLE_REVEAL);
    let revealing = wait.clone();
    let waits = super::webview::after_reveal(
        wait.window,
        Box::new(move |result| answer(&revealing, result.map(|()| layout_clock()))),
    );
    if !waits {
        answer(wait, Ok(layout_clock()));
    }
}

/// Ends the wait with its answer.
fn answer(wait: &Rc<SettledWait>, result: Result<f64, String>) {
    SETTLING.with(|settling| {
        settling
            .borrow_mut()
            .retain(|other| !Rc::ptr_eq(other, wait))
    });
    (wait.done)(result);
}

/// Resumes the settled waits of window that wait for the end of its transactions once it has none. It runs on the UI thread after a
/// transaction of the window ended and after its waiting preparations started.
fn settle_window(window: Handle) {
    if !layout_idle(window) {
        return;
    }
    let resumed: Vec<Rc<SettledWait>> = SETTLING.with(|settling| {
        settling
            .borrow()
            .iter()
            .filter(|wait| wait.window == window && wait.stage.get() == SETTLE_TRANSACTION)
            .cloned()
            .collect()
    });
    for wait in resumed {
        settle(&wait);
    }
}

/// The answer of a refresh wait of a window that is not shown or on no monitor.
const NO_SCREEN: &str = "the window is on no screen";

/// The answer function of a refresh wait.
type RefreshAnswer = Box<dyn Fn(Result<f64, String>)>;

thread_local! {
    /// The answer of each refresh wait that has not answered, by its number, because its thread answers on the UI thread.
    static REFRESH_WAITS: RefCell<HashMap<u64, RefreshAnswer>> = RefCell::default();
}

/// The number of the last refresh wait.
static REFRESH_NUMBERS: AtomicU64 = AtomicU64::new(0);

/// Calls done once on the UI thread after the next vertical blank of the output that shows window, with the target time of the
/// refresh after it (ms, the clock of the capture): the time of the blank plus the refresh period of the rate of the monitor, which it
/// reads at the blank (docs/spec/native-surfaces.md#windows). The wait runs on a thread of its own, because WaitForVBlank holds its
/// thread until the blank. A window that is not shown, a destroyed one among them, or that is on no monitor answers that it is on no
/// screen at once. Call it on the UI thread.
pub fn after_refresh(window: Handle, done: RefreshAnswer) -> Result<(), String> {
    let shown = HWND(window as *mut c_void);
    let visible = unsafe { IsWindowVisible(shown) }.as_bool();
    let monitor = unsafe { MonitorFromWindow(shown, MONITOR_DEFAULTTONULL) };
    if !visible || monitor.is_invalid() {
        done(Err(NO_SCREEN.to_string()));
        return Ok(());
    }
    let number = REFRESH_NUMBERS.fetch_add(1, Ordering::Relaxed) + 1;
    REFRESH_WAITS.with(|waits| waits.borrow_mut().insert(number, done));
    let monitor = monitor.0 as isize;
    crate::routine::spawn_named("display-refresh-wait", move || {
        let refreshed = wait_for_refresh(HMONITOR(monitor as *mut c_void));
        let answer = post(Box::new(move || {
            let done = REFRESH_WAITS.with(|waits| waits.borrow_mut().remove(&number));
            if let Some(done) = done {
                done(refreshed);
            }
        }));
        if let Err(failure) = answer {
            super::application_log::log_error(
                "display refresh wait",
                format!("window {window:#x}: {failure}"),
            );
        }
    });
    Ok(())
}

/// Waits for the next vertical blank of the DXGI output of monitor and returns the target time of the refresh after it on the clock
/// of the capture (ms).
fn wait_for_refresh(monitor: HMONITOR) -> Result<f64, String> {
    let output = monitor_output(monitor)?;
    unsafe { output.WaitForVBlank() }.map_err(|e| error("IDXGIOutput.WaitForVBlank", e))?;
    let blank = monotonic_ns()?;
    let rate = monitor_refresh_rate(monitor)?.ok_or_else(|| {
        format!(
            "the monitor {:#x} reports no refresh rate",
            monitor.0 as Handle
        )
    })?;
    Ok(blank as f64 / 1e6 + 1000.0 / f64::from(rate))
}

/// The DXGI output of monitor among the outputs of every adapter.
fn monitor_output(monitor: HMONITOR) -> Result<IDXGIOutput, String> {
    let factory: IDXGIFactory1 =
        unsafe { CreateDXGIFactory1() }.map_err(|e| error("CreateDXGIFactory1", e))?;
    let mut adapters = 0;
    loop {
        let adapter = match unsafe { factory.EnumAdapters(adapters) } {
            Ok(adapter) => adapter,
            Err(failure) if failure.code() == DXGI_ERROR_NOT_FOUND => {
                return Err(format!(
                    "the monitor {:#x} has no DXGI output",
                    monitor.0 as Handle
                ));
            }
            Err(failure) => return Err(error("IDXGIFactory.EnumAdapters", failure)),
        };
        adapters += 1;
        let mut outputs = 0;
        loop {
            let output = match unsafe { adapter.EnumOutputs(outputs) } {
                Ok(output) => output,
                Err(failure) if failure.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(failure) => return Err(error("IDXGIAdapter.EnumOutputs", failure)),
            };
            outputs += 1;
            let desc = unsafe { output.GetDesc() }.map_err(|e| error("IDXGIOutput.GetDesc", e))?;
            if desc.Monitor == monitor {
                return Ok(output);
            }
        }
    }
}

#[cfg(test)]
pub(super) fn holds_presentation(present: Handle) -> bool {
    PRESENTATIONS.with(|presentations| presentations.borrow().contains_key(&present))
}

#[cfg(test)]
pub(super) fn settled_stages() -> Vec<(Handle, &'static str)> {
    SETTLING.with(|settling| {
        settling
            .borrow()
            .iter()
            .map(|wait| (wait.window, wait.stage.get()))
            .collect()
    })
}

#[cfg(test)]
#[path = "layout_test.rs"]
mod tests;
