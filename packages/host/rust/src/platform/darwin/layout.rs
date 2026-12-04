//! The surface placement transaction.

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::framework::PlatformWebview;
use block2::{Block, RcBlock};

use super::super::Handle;

/// Starts the surface placement transaction ticket of the window. Whether the start is allowed is passed to ready.
pub fn begin(window: Handle, ticket: u64, ready: Box<dyn Fn(bool)>) {
    unsafe extern "C" {
        fn surfaceLayoutBegin(owner: *mut c_void, ticket: u64, ready: &Block<dyn Fn(i32)>);
    }
    let ready = RcBlock::new(move |allowed: i32| ready(allowed != 0));
    unsafe { surfaceLayoutBegin(window as *mut c_void, ticket, &ready) }
}

/// Settles the surface placement transaction ticket and returns whether it was settled.
pub fn commit(window: Handle, ticket: u64) -> bool {
    unsafe extern "C" {
        fn surfaceLayoutCommit(owner: *mut c_void, ticket: u64) -> bool;
    }
    unsafe { surfaceLayoutCommit(window as *mut c_void, ticket) }
}

/// Joins the view webview to the surface placement transaction of the window with ticket. The native join ends by the
/// presentation of the view, which runs presented once, by an end of its own, which runs ended once with its reason, or by the
/// returned abandon, whichever comes first. The native side calls neither for a join that the abandon or a cancel ended.
pub fn join_view(
    window: Handle,
    ticket: u64,
    view: Handle,
    presented: Box<dyn FnOnce() + Send>,
    ended_by: Box<dyn FnOnce(&str) + Send>,
) -> Result<Option<crate::platform::ViewAbandon>, String> {
    unsafe extern "C" {
        fn surfaceLayoutJoinViewEnds(
            owner: *mut c_void,
            ticket: u64,
            view: *mut c_void,
            presented: &Block<dyn Fn()>,
            ended: &Block<dyn Fn(*const c_char)>,
        ) -> bool;
        fn surfaceLayoutAbandonView(owner: *mut c_void, view: *mut c_void) -> bool;
    }
    let ended = Arc::new(AtomicBool::new(false));
    let presented_slot = RefCell::new(Some(presented));
    let presented_ended = ended.clone();
    let done = RcBlock::new(move || {
        presented_ended.store(true, Ordering::SeqCst);
        if let Some(presented) = presented_slot.borrow_mut().take() {
            presented();
        }
    });
    let ended_slot = RefCell::new(Some(ended_by));
    let reason_ended = ended.clone();
    let end = RcBlock::new(move |reason: *const c_char| {
        reason_ended.store(true, Ordering::SeqCst);
        let text = if reason.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(reason) }
                .to_string_lossy()
                .into_owned()
        };
        if let Some(ended_by) = ended_slot.borrow_mut().take() {
            ended_by(&text);
        }
    });
    let joined = unsafe {
        surfaceLayoutJoinViewEnds(
            window as *mut c_void,
            ticket,
            view as *mut c_void,
            &done,
            &end,
        )
    };
    if !joined {
        return Ok(None);
    }
    Ok(Some(Box::new(move || {
        if ended.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        if unsafe { surfaceLayoutAbandonView(window as *mut c_void, view as *mut c_void) } {
            Ok(())
        } else {
            Err("the native layout transaction has no open join of the view".to_string())
        }
    })))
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

/// Registers the one observer of the layout transactions of the process in the library: its blocks give each start to the
/// observer of observe_layout and each end to that observer and to the watch of watch_ends. A transaction that ends before the
/// host watches the ends has no wait of the host, because the host starts its waits after its watch.
fn observe_native() {
    unsafe extern "C" {
        fn surfaceLayoutObserve(
            started: &Block<dyn Fn(*mut c_void)>,
            ended: &Block<dyn Fn(*mut c_void)>,
        );
    }
    let started = RcBlock::new(|window: *mut c_void| {
        let observed = observer().as_ref().map(|(started, _)| Arc::clone(started));
        if let Some(started) = observed {
            started(window as Handle);
        }
    });
    let end = RcBlock::new(|window: *mut c_void| {
        let observed = observer().as_ref().map(|(_, ended)| Arc::clone(ended));
        if let Some(ended) = observed {
            ended(window as Handle);
        }
        if let Some(ended) = ENDED.get() {
            ended(window as Handle);
        }
    });
    unsafe { surfaceLayoutObserve(&started, &end) }
}

/// Calls started with the window on the main thread when a preparation of a window starts and ended when the transaction of the
/// window ends, in place of the earlier observer. The library keeps one observer of the layout transactions of the process, so
/// the host registers it and gives each start and end to this observer, and each end also to the watch of watch_ends.
pub fn observe_layout(
    started: Box<dyn Fn(Handle) + Send + Sync>,
    ended: Box<dyn Fn(Handle) + Send + Sync>,
) {
    *observer() = Some((started.into(), ended.into()));
    observe_native();
}

/// Calls ended with the window on the main thread each time a layout transaction of a window ends, beside the observer of
/// observe_layout. Call it once.
pub fn watch_ends(ended: Box<dyn Fn(Handle) + Send + Sync>) -> Result<(), String> {
    ENDED
        .set(ended)
        .map_err(|_| "the ends of the layout transactions are already watched".to_string())?;
    observe_native();
    Ok(())
}

/// Cancels the surface placement transaction in progress of the window.
pub fn cancel(window: Handle) {
    unsafe extern "C" {
        fn surfaceLayoutCancel(owner: *mut c_void);
    }
    unsafe { surfaceLayoutCancel(window as *mut c_void) }
}

/// Cancels the exact queued or active surface placement transaction of window.
pub fn cancel_ticket(window: Handle, ticket: u64) {
    unsafe extern "C" {
        fn surfaceLayoutCancelTicket(owner: *mut c_void, ticket: u64);
    }
    unsafe { surfaceLayoutCancelTicket(window as *mut c_void, ticket) }
}

/// Sets the title bar of the window to height (pt) when a new page starts. A visible window is set inside the start
/// transaction of ticket and committed together with the first presentation of the new page. The result is passed to
/// ready.
pub fn start_page(
    window: Handle,
    ticket: u64,
    height: f64,
    ready: Box<dyn Fn(Result<(), String>)>,
) {
    unsafe extern "C" {
        fn surfaceLayoutStartPage(
            owner: *mut c_void,
            ticket: u64,
            height: f64,
            ready: &Block<dyn Fn(*const c_char)>,
        );
    }
    let ready = RcBlock::new(move |failure: *const c_char| {
        if failure.is_null() {
            ready(Ok(()));
        } else {
            ready(Err(unsafe { CStr::from_ptr(failure) }
                .to_string_lossy()
                .into_owned()));
        }
    });
    unsafe { surfaceLayoutStartPage(window as *mut c_void, ticket, height, &ready) }
}

/// Checks the presentation readiness of the app document before the open placement is committed.
pub fn after_presentation(view: &PlatformWebview, done: Box<dyn Fn()>) {
    unsafe extern "C" {
        fn surfaceLayoutAfterPresentation(view: *mut c_void, done: &Block<dyn Fn()>);
    }
    let done = RcBlock::new(done);
    unsafe { surfaceLayoutAfterPresentation(view.inner().cast(), &done) }
}

/// Calls done after the main page of window presented the rendering update that shows the drawing of the preparation
/// ticket, or with the failure of the wait.
pub fn after_drawn(window: Handle, ticket: u64, done: Box<dyn Fn(Result<(), String>)>) {
    unsafe extern "C" {
        fn surfaceLayoutAfterDrawn(
            window: *mut c_void,
            ticket: u64,
            done: &Block<dyn Fn(*const c_char)>,
        );
    }
    let done = RcBlock::new(move |failure: *const c_char| {
        if failure.is_null() {
            done(Ok(()));
        } else {
            done(Err(unsafe { CStr::from_ptr(failure) }
                .to_string_lossy()
                .into_owned()));
        }
    });
    unsafe { surfaceLayoutAfterDrawn(window as *mut c_void, ticket, &done) }
}

/// Makes the block of the main web view. The block crosses main-thread steps in the hands of the caller, so it is a copy
/// that `after_settled` releases.
pub fn main_presentation(view: &PlatformWebview) -> Handle {
    unsafe extern "C" {
        fn surfaceLayoutMainPresentation(view: *mut c_void) -> *mut c_void;
        fn _Block_copy(block: *const c_void) -> *mut c_void;
    }
    unsafe { _Block_copy(surfaceLayoutMainPresentation(view.inner().cast())) as Handle }
}

/// When the window has no open surface placement transaction, checks the render completion of the block and the visible
/// app document, and then calls done with the presentation time (ms) of that screen.
pub fn after_settled(window: Handle, present: Handle, done: Box<dyn Fn(Result<f64, String>)>) {
    unsafe extern "C" {
        fn _Block_release(block: *const c_void);
        fn surfaceLayoutAfterSettled(
            window: *mut c_void,
            present: *mut c_void,
            done: &Block<dyn Fn(f64, *const c_char)>,
        );
    }
    let done = RcBlock::new(move |displayed: f64, error: *const c_char| {
        if error.is_null() {
            done(Ok(displayed));
        } else {
            let message = unsafe { CStr::from_ptr(error) }
                .to_string_lossy()
                .into_owned();
            done(Err(message));
        }
    });
    unsafe {
        surfaceLayoutAfterSettled(window as *mut c_void, present as *mut c_void, &done);
        _Block_release(present as *const c_void);
    }
}

/// Calls done at the next refresh of the display of window with the target time of the refresh after it (ms), or with the error
/// of a window on no screen.
pub fn after_refresh(window: Handle, done: Box<dyn Fn(Result<f64, String>)>) {
    unsafe extern "C" {
        fn surfaceLayoutAfterRefresh(window: *mut c_void, done: &Block<dyn Fn(f64, *const c_char)>);
    }
    let done = RcBlock::new(move |refreshed: f64, error: *const c_char| {
        if error.is_null() {
            done(Ok(refreshed));
        } else {
            let message = unsafe { CStr::from_ptr(error) }
                .to_string_lossy()
                .into_owned();
            done(Err(message));
        }
    });
    unsafe { surfaceLayoutAfterRefresh(window as *mut c_void, &done) }
}

pub fn inject_settled_failure() {
    unsafe extern "C" {
        fn surfaceLayoutInjectSettledFailure();
    }
    unsafe { surfaceLayoutInjectSettledFailure() }
}
