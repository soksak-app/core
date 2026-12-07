//! The layout transactions of the windows, their presentation waits and the start of a page of a window through the native
//! library (host_api_layout.h, docs/spec/native-surfaces.md#layout-transaction). A window is the address of its `GtkWindow`.
//! Each wait hands the library a context, the box of its function, which the host callback of the wait takes back on the thread that runs the default GLib
//! main context: native_layout_ready, native_presentation_done, native_drawn_done and native_settled_done once each, and
//! native_join_ended once for a join that presents. A join that an abandon or a cancel ends gets no callback, so its context
//! is taken back by the abandon or by the end of the transaction of its window, which the library reports after every join of
//! the transaction ended.

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::framework::PlatformWebview;

use super::super::Handle;

unsafe extern "C" {
    fn nativeLayoutObserve();
    fn nativeWindowStartPage(window: usize, ticket: u64, height: f64, callback: usize);
    fn nativeWindowLayoutBegin(window: usize, ticket: u64, callback: usize);
    fn main_surfaceLayoutCommit(window: usize, ticket: u64) -> bool;
    fn main_surfaceLayoutCancel(window: usize);
    fn main_surfaceLayoutCancelTicket(window: usize, ticket: u64);
    fn nativeWindowJoinView(window: usize, ticket: u64, view: *mut c_void, callback: usize)
    -> bool;
    fn main_surfaceLayoutAbandonView(window: usize, view: *mut c_void) -> bool;
    fn nativeWebviewAfterPresentation(view: *mut c_void, callback: usize) -> bool;
    fn nativeWindowAfterDrawn(window: usize, ticket: u64, callback: usize) -> bool;
    fn nativeWindowMainPresentation(window: usize) -> *mut c_void;
    fn main_sp_window_main_webview(window: usize) -> *mut c_void;
    fn nativeFunctionPresentation(present: usize) -> *mut c_void;
    fn main_sp_host_presentation_complete(completion: *mut c_void, failure: *const c_char);
    fn nativeWindowAfterSettled(window: usize, present: *mut c_void, callback: usize);
    fn nativeWindowAfterRefresh(window: usize, callback: usize);
    fn main_surfaceLayoutInjectSettledFailure();
    fn free(pointer: *mut c_void);
}

/// A function that receives the window of a layout transaction.
type LayoutReport = Arc<dyn Fn(Handle) + Send + Sync>;

/// The functions of the observer that observe_layout registered: the start and the end of each transaction.
static OBSERVER: Mutex<Option<(LayoutReport, LayoutReport)>> = Mutex::new(None);

/// The function that receives the window of each ended transaction for the waits of the host, beside the observer. Only one
/// is kept.
static ENDED: OnceLock<Box<dyn Fn(Handle) + Send + Sync>> = OnceLock::new();

fn observer() -> std::sync::MutexGuard<'static, Option<(LayoutReport, LayoutReport)>> {
    OBSERVER
        .lock()
        // default: a lock that a panicking thread poisoned still holds the functions of the observer, which this call reads or
        // replaces; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
}

/// Keeps started and ended as the observer of the layout transactions in place of the earlier observer, without the
/// registration in the library.
fn observe(started: Box<dyn Fn(Handle) + Send + Sync>, ended: Box<dyn Fn(Handle) + Send + Sync>) {
    *observer() = Some((started.into(), ended.into()));
}

/// Keeps ended as the watch of the ends of the transactions, without the registration in the library. Only one is kept.
fn watch(ended: Box<dyn Fn(Handle) + Send + Sync>) -> Result<(), String> {
    ENDED
        .set(ended)
        .map_err(|_| "the ends of the layout transactions are already watched".to_string())
}

/// Calls started with the window when a preparation of a window starts and ended when the transaction of the window ends, in
/// place of the earlier observer. The library keeps one observer of the layout transactions of the process, so the host
/// registers it and gives each start and end to this observer, and each end also to the watch of watch_ends.
pub fn observe_layout(
    started: Box<dyn Fn(Handle) + Send + Sync>,
    ended: Box<dyn Fn(Handle) + Send + Sync>,
) {
    observe(started, ended);
    // SAFETY: the function takes no arguments and runs its body on the main thread.
    unsafe { nativeLayoutObserve() };
}

/// Calls ended with the window each time a layout transaction of a window ends, beside the observer of observe_layout. Call it
/// once.
pub fn watch_ends(ended: Box<dyn Fn(Handle) + Send + Sync>) -> Result<(), String> {
    watch(ended)?;
    // SAFETY: the function takes no arguments and runs its body on the main thread.
    unsafe { nativeLayoutObserve() };
    Ok(())
}

/// The callback native_layout_started: gives the window to the observer of observe_layout.
pub extern "C" fn started(window: usize) {
    let observed = observer().as_ref().map(|(started, _)| Arc::clone(started));
    if let Some(started) = observed {
        started(window as Handle);
    }
}

/// The callback native_layout_ended: takes back the contexts of the joins of the window that a cancel ended, and gives the window
/// to the observer of observe_layout and to the function of watch_ends. A transaction that ends before the host watches the ends
/// has no wait of the host, because the host starts its waits after its watch.
pub extern "C" fn ended(window: usize) {
    drop(take_joins(window));
    let observed = observer().as_ref().map(|(_, ended)| Arc::clone(ended));
    if let Some(ended) = observed {
        ended(window as Handle);
    }
    if let Some(ended) = ENDED.get() {
        ended(window as Handle);
    }
}

/// The function that receives the result of a start of a page. The library returns it through the host callback
/// native_start_page_ready, once.
struct StartPage(Box<dyn Fn(Result<(), String>)>);

/// Sets the title bar of the window to height (pt) when a new page starts, which on Linux checks the height and the registration
/// of the main web view, because no title bar lies in the page (packages/native/src/platform/linux/webview.c). The result is
/// passed to ready.
pub fn start_page(
    window: Handle,
    ticket: u64,
    height: f64,
    ready: Box<dyn Fn(Result<(), String>)>,
) {
    let context = Box::into_raw(Box::new(StartPage(ready))) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library returns the context once through native_start_page_ready.
    unsafe { nativeWindowStartPage(window, ticket, height, context) };
}

/// The callback native_start_page_ready: gives the result of a start of a page to its function and releases it.
pub extern "C" fn start_page_ready(context: usize, failure: *mut c_char) {
    // SAFETY: the context is a StartPage of start_page, which the library returns once.
    let start = unsafe { Box::from_raw(context as *mut StartPage) };
    if failure.is_null() {
        (start.0)(Ok(()));
    } else {
        // SAFETY: the library passes a NUL-terminated text that lives during the call.
        (start.0)(Err(unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned()));
    }
}

/// Reads a text that the library lends for the call of a callback.
fn borrowed_text(text: *const c_char) -> String {
    // SAFETY: the library passes a NUL-terminated text that lives during the call.
    unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned()
}

/// The function of a preparation that waits for its start.
struct Ready(Box<dyn Fn(bool)>);

/// Starts the preparation ticket of the window and passes to ready whether it started.
pub fn begin(window: Handle, ticket: u64, ready: Box<dyn Fn(bool)>) {
    let context = Box::into_raw(Box::new(Ready(ready))) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library answers the context once through native_layout_ready.
    unsafe { nativeWindowLayoutBegin(window, ticket, context) }
}

/// The callback native_layout_ready: answers the preparation of the context and releases it.
pub extern "C" fn ready(context: usize, allowed: bool) {
    // SAFETY: the context is the box of begin, which the library answers once.
    let ready = unsafe { Box::from_raw(context as *mut Ready) };
    (ready.0)(allowed);
}

/// Commits the transaction of the window when ticket is its preparation and returns whether it did.
pub fn commit(window: Handle, ticket: u64) -> bool {
    // SAFETY: window is the address of a GtkWindow.
    unsafe { main_surfaceLayoutCommit(window, ticket) }
}

/// Cancels the transaction of the window and refuses its waiting preparations.
pub fn cancel(window: Handle) {
    // SAFETY: window is the address of a GtkWindow.
    unsafe { main_surfaceLayoutCancel(window) }
}

/// Cancels only the waiting or open preparation ticket of the window.
pub fn cancel_ticket(window: Handle, ticket: u64) {
    // SAFETY: window is the address of a GtkWindow.
    unsafe { main_surfaceLayoutCancelTicket(window, ticket) }
}

/// The functions of a join: presented runs when the view presents, and ended is the end that the host did not
/// ask for, which the library reports with a reason.
struct Join {
    presented: Box<dyn FnOnce() + Send>,
    ended: Box<dyn FnOnce(&str) + Send>,
}

/// The context of each join that has not ended, with its window.
static JOINS: Mutex<Option<HashMap<usize, usize>>> = Mutex::new(None);

fn joins() -> std::sync::MutexGuard<'static, Option<HashMap<usize, usize>>> {
    JOINS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the contexts of the joins, which this call reads or
        // changes; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
}

/// Removes the context of a join from the joins that have not ended and returns its functions, or None when it already ended.
fn take_join(context: usize) -> Option<Box<Join>> {
    joins()
        .as_mut()
        .and_then(|contexts| contexts.remove(&context))
        // SAFETY: the context is the box of join_view, which only one end takes back.
        .map(|_| unsafe { Box::from_raw(context as *mut Join) })
}

/// Removes the contexts of the joins of window and returns their functions.
fn take_joins(window: usize) -> Vec<Join> {
    let mut guard = joins();
    let Some(contexts) = guard.as_mut() else {
        return Vec::new();
    };
    let ended: Vec<usize> = contexts
        .iter()
        .filter(|(_, owner)| **owner == window)
        .map(|(context, _)| *context)
        .collect();
    ended
        .into_iter()
        .map(|context| {
            contexts.remove(&context);
            // SAFETY: the context is the box of join_view, which only one end takes back.
            *unsafe { Box::from_raw(context as *mut Join) }
        })
        .collect()
}

/// Joins the view to the open transaction of the window with ticket. presented runs when the view presents, and ended with
/// the reason of an end that the host did not ask for. The returned abandon ends the join without a presentation; it is None
/// when no transaction of ticket is open or its commit has begun.
pub fn join_view(
    window: Handle,
    ticket: u64,
    view: Handle,
    presented: Box<dyn FnOnce() + Send>,
    ended: Box<dyn FnOnce(&str) + Send>,
) -> Result<Option<crate::platform::ViewAbandon>, String> {
    let context = Box::into_raw(Box::new(Join { presented, ended })) as usize;
    joins()
        .get_or_insert_with(HashMap::new)
        .insert(context, window);
    // SAFETY: window is the address of a GtkWindow and view the address of a WebKitWebView; the library answers the context
    // through native_join_ended at most once.
    if !unsafe { nativeWindowJoinView(window, ticket, view as *mut c_void, context) } {
        drop(take_join(context));
        return Ok(None);
    }
    Ok(Some(Box::new(move || {
        // A join whose view presented or whose transaction ended has nothing to abandon.
        if take_join(context).is_none() {
            return Ok(());
        }
        // SAFETY: window is the address of a GtkWindow and view the address of a WebKitWebView.
        if unsafe { main_surfaceLayoutAbandonView(window, view as *mut c_void) } {
            Ok(())
        } else {
            Err("the native layout transaction has no open join of the view".to_string())
        }
    })))
}

/// The callback native_join_ended: runs presented for no reason and ended with a reason, once.
pub extern "C" fn join_ended(context: usize, reason: *mut c_char) {
    let Some(join) = take_join(context) else {
        eprintln!(
            "native callback native_join_ended arrived for a join that already ended or was never made"
        );
        std::process::abort();
    };
    if reason.is_null() {
        (join.presented)();
    } else {
        (join.ended)(&borrowed_text(reason));
    }
}

/// The function of a presentation wait.
struct Presented(Box<dyn Fn()>);

/// Calls done after the presentation update of the web view.
pub fn after_presentation(view: &PlatformWebview, done: Box<dyn Fn()>) -> Result<(), String> {
    let context = Box::into_raw(Box::new(Presented(done))) as usize;
    // SAFETY: the address is the WebKitWebView of the web view, and the library answers the context once.
    if unsafe { nativeWebviewAfterPresentation(view.inner(), context) } {
        return Ok(());
    }
    // SAFETY: the library refused the context, so it holds no reference to it.
    drop(unsafe { Box::from_raw(context as *mut Presented) });
    Err("the web view has no presentation wait: it is no web view".into())
}

/// The callback native_presentation_done: runs the function of the wait and releases it.
pub extern "C" fn presentation_done(context: usize) {
    // SAFETY: the context is the box of after_presentation, which the library answers once.
    let done = unsafe { Box::from_raw(context as *mut Presented) };
    (done.0)();
}

/// The function of a wait that answers a failure.
struct Answered(Box<dyn Fn(Result<(), String>)>);

/// Calls done after the main page of the window presented the rendering update that shows the drawing of the preparation
/// ticket, or with the failure of the wait.
pub fn after_drawn(
    window: Handle,
    ticket: u64,
    done: Box<dyn Fn(Result<(), String>)>,
) -> Result<(), String> {
    let context = Box::into_raw(Box::new(Answered(done))) as usize;
    // SAFETY: window is the address of a GtkWindow, and the library answers the context once.
    if unsafe { nativeWindowAfterDrawn(window, ticket, context) } {
        return Ok(());
    }
    // SAFETY: the library refused the context, so it holds no reference to it.
    drop(unsafe { Box::from_raw(context as *mut Answered) });
    Err("the window has no registered main page".into())
}

/// The callback native_drawn_done: answers the wait of the context and releases it.
pub extern "C" fn drawn_done(context: usize, failure: *mut c_char) {
    // SAFETY: the context is the box of after_drawn, which the library answers once.
    let done = unsafe { Box::from_raw(context as *mut Answered) };
    if failure.is_null() {
        (done.0)(Ok(()));
    } else {
        (done.0)(Err(borrowed_text(failure)));
    }
}

/// Makes the presentation of the main page of the window of view, which the caller passes to after_settled.
pub fn main_presentation(view: &PlatformWebview) -> Result<Handle, String> {
    let window = view.ns_window() as usize;
    // SAFETY: window is the address of the GtkWindow of the web view.
    let main = unsafe { main_sp_window_main_webview(window) };
    if main != view.inner() {
        return Err(format!(
            "the web view {:#x} is not the registered main web view of its window",
            view.inner() as usize
        ));
    }
    // SAFETY: as above.
    let present = unsafe { nativeWindowMainPresentation(window) };
    if present.is_null() {
        return Err("the window has no main presentation".into());
    }
    Ok(present as Handle)
}

/// Makes the presentation of a window without a main web view, which the caller passes to after_settled: the settled wait calls
/// present through native_settled_present.
pub fn function_presentation(present: crate::platform::Present) -> Result<Handle, String> {
    let context = Box::into_raw(Box::new(present)) as usize;
    // SAFETY: the library keeps the context until the presentation ends, which native_settled_present_ended reports once.
    let made = unsafe { nativeFunctionPresentation(context) };
    if made.is_null() {
        // SAFETY: the library made no presentation, so it holds no reference to the context.
        drop(unsafe { Box::from_raw(context as *mut crate::platform::Present) });
        return Err("the native library made no function presentation".into());
    }
    Ok(made as Handle)
}

/// The completion of one presentation of a function, which the library takes back once through
/// main_sp_host_presentation_complete: an answer that the function drops without calling it completes the presentation with
/// its failure, because the settled wait waits for it.
struct Completion(Option<usize>);

impl Completion {
    fn complete(&mut self, answer: Result<(), String>) {
        let Some(completion) = self.0.take() else {
            return;
        };
        let failure = match answer {
            Ok(()) => None,
            // default: a failure text with a NUL byte is cut at that byte, which keeps the text before it.
            Err(text) => Some(std::ffi::CString::new(text.replace('\0', " ")).unwrap_or_default()),
        };
        let failure_pointer = failure
            .as_ref()
            .map_or(std::ptr::null(), |text| text.as_ptr());
        // SAFETY: completion is the completion of native_settled_present, which the library takes back once on the main thread,
        // and the text lives during the call.
        unsafe { main_sp_host_presentation_complete(completion as *mut c_void, failure_pointer) }
    }
}

impl Drop for Completion {
    fn drop(&mut self) {
        self.complete(Err(
            "the presentation of the window ended without an answer".into(),
        ));
    }
}

/// The callback native_settled_present: calls the function of the presentation of the context, whose answer completes the
/// presentation once.
pub extern "C" fn settled_present(context: usize, presented: *mut c_void) {
    // SAFETY: the context is the box of function_presentation, which lives until native_settled_present_ended.
    let present = unsafe { &*(context as *const crate::platform::Present) };
    let completion = std::rc::Rc::new(std::cell::RefCell::new(Completion(Some(
        presented as usize,
    ))));
    let answer = std::rc::Rc::clone(&completion);
    if let Err(error) = present(Box::new(move |answered| {
        answer.borrow_mut().complete(answered)
    })) {
        completion.borrow_mut().complete(Err(error));
    }
}

/// The callback native_settled_present_ended: releases the function of the presentation of the context.
pub extern "C" fn settled_present_ended(context: usize) {
    // SAFETY: the context is the box of function_presentation, which the library reports ended once.
    drop(unsafe { Box::from_raw(context as *mut crate::platform::Present) });
}

/// The function of a wait that answers a time or a failure.
struct Timed(Box<dyn Fn(Result<f64, String>)>);

fn timed_context(done: Box<dyn Fn(Result<f64, String>)>) -> usize {
    Box::into_raw(Box::new(Timed(done))) as usize
}

/// Takes the presentation present and calls done after it brought the window to the screen while no transaction of the window
/// is open, with the time of the paint of the next frame (ms, CLOCK_MONOTONIC).
pub fn after_settled(window: Handle, present: Handle, done: Box<dyn Fn(Result<f64, String>)>) {
    // SAFETY: window is the address of a GtkWindow and present a presentation of nativeWindowMainPresentation, which the library
    // takes; the library answers the context once.
    unsafe { nativeWindowAfterSettled(window, present as *mut c_void, timed_context(done)) }
}

/// Calls done at the next frame of the window with the time of the refresh after it (ms, CLOCK_MONOTONIC), or with the error of
/// a window that is not mapped.
pub fn after_refresh(window: Handle, done: Box<dyn Fn(Result<f64, String>)>) {
    // SAFETY: window is the address of a GtkWindow, and the library answers the context once.
    unsafe { nativeWindowAfterRefresh(window, timed_context(done)) }
}

/// The callback native_settled_done: answers the wait of the context, frees the message that the library passed, and releases
/// the context.
pub extern "C" fn settled_done(context: usize, time: f64, message: *mut c_char) {
    // SAFETY: the context is the box of after_settled or after_refresh, which the library answers once.
    let done = unsafe { Box::from_raw(context as *mut Timed) };
    if message.is_null() {
        (done.0)(Ok(time));
        return;
    }
    let text = borrowed_text(message);
    // SAFETY: the library passes a message allocated with malloc to the host, which frees it once.
    unsafe { free(message.cast()) };
    (done.0)(Err(text));
}

/// Makes the next settled wait fail once.
pub fn inject_settled_failure() {
    // SAFETY: the function takes no arguments.
    unsafe { main_surfaceLayoutInjectSettledFailure() }
}

#[cfg(test)]
#[path = "layout_test.rs"]
mod layout_test;
