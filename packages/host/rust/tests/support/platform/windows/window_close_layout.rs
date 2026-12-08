//! The scenarios of tests/window_close_layout_test.rs on Windows: the close of a window and its layout transactions on the real
//! platform. The window is a top-level window of the test thread, and the main queue of the UI works is the task window of the UI
//! thread, which the first work that the main thread queues starts on that thread; the messages of the thread run its works.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use soksak_host::platform::{self, Handle, Platform};
use soksak_host::windows::{WindowClose, WindowData};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, MSG,
    MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, TranslateMessage,
    WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
};
use windows::core::w;

use crate::main_thread::{self, MainTest};

/// The longest time that the test waits for the works of the UI queue; a wait that ends later is a failure of the test.
const WAIT: Duration = Duration::from_secs(10);

/// A hidden top-level window of the test thread with the title bar of a framework window, which is destroyed when the value is
/// dropped.
pub struct TitledWindow(HWND);

impl TitledWindow {
    pub fn new() -> Result<TitledWindow, String> {
        // SAFETY: the system registers the class STATIC for every process, so the call names no class of the test.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("soksak test window"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                400,
                300,
                None,
                None,
                None,
                None,
            )
        }
        .map_err(|error| format!("create the window: {error}"))?;
        Ok(TitledWindow(window))
    }

    pub fn handle(&self) -> Handle {
        self.0.0 as Handle
    }
}

impl Drop for TitledWindow {
    fn drop(&mut self) {
        // SAFETY: the window belongs to the test thread and is destroyed once.
        if let Err(error) = unsafe { DestroyWindow(self.0) } {
            eprintln!("destroy the window: {error}");
        }
    }
}

/// Queues a work after the works that the UI queue holds and runs the messages of the test thread until it ran, so every work
/// queued before it ran.
fn drain_ui_queue(platform: &dyn Platform) -> Result<(), String> {
    let ran = Arc::new(AtomicBool::new(false));
    let marked = ran.clone();
    platform.enqueue_ui(Box::new(move || marked.store(true, Ordering::SeqCst)))?;
    let start = Instant::now();
    while !ran.load(Ordering::SeqCst) {
        let Some(rest) = WAIT.checked_sub(start.elapsed()) else {
            return Err(format!(
                "the UI queue did not run its works within {WAIT:?}"
            ));
        };
        // SAFETY: the wait returns at the next message of the thread or after the rest of the time.
        unsafe { MsgWaitForMultipleObjects(None, false, rest.as_millis() as u32, QS_ALLINPUT) };
        let mut message = MSG::default();
        // SAFETY: message receives each message of the test thread, which the loop dispatches to its window.
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            // default: the answer of TranslateMessage tells only whether the message was a key that gave a character.
            let _translated = unsafe { TranslateMessage(&message) };
            // SAFETY: the message came from PeekMessageW of this thread.
            unsafe { DispatchMessageW(&message) };
        }
    }
    Ok(())
}

/// Begins the layout transaction ticket of window and returns whether the begin was allowed in its call.
fn begin(platform: &dyn Platform, window: Handle, ticket: u64) -> Result<(), String> {
    let allowed = Rc::new(Cell::new(None));
    let answer = allowed.clone();
    platform.begin_layout(
        window,
        ticket,
        Box::new(move |began| answer.set(Some(began))),
    )?;
    match allowed.get() {
        Some(true) => Ok(()),
        other => Err(format!(
            "the layout {ticket} of the window did not begin in its call: {other:?}"
        )),
    }
}

// The close of a window cancels every layout transaction of the window in the step of the close, while the framework still holds the
// native window, and queues no work that names the window: the framework releases a closed window, and a work that runs after that
// release would cancel the transaction of a later window that the system placed at the same handle
// (docs/spec/native-surfaces.md#layout-transaction). The window of the test stays open after the close, so its handle stands for that
// later window, and the UI queue holds the works that the destruction of the window queued until that window began its layout,
// because the test runs the messages of its thread only after that begin.
// contract: window-close.layout.cancelled-in-close-step
fn the_close_of_a_window_cancels_its_layout_in_the_step_of_the_close() -> Result<(), String> {
    let platform = platform::current()?;
    let window = TitledWindow::new()?;
    let owner = window.handle();
    let close = WindowClose {
        label: "main".to_string(),
        data: Arc::new(WindowData::default()),
        platform,
        owner,
        responder_observation: platform.observe_responder(owner, Box::new(|| {}))?,
        cursor_observation: platform.observe_cursor(owner, Box::new(|| {}))?,
        sheet_observation: platform.observe_sheet(owner, Box::new(|| {}))?,
    };
    let mut failures = Vec::new();
    begin(platform, owner, 1)?;
    if close.requested(|| panic!("a window whose page is not ready asked its page")) {
        return Err("a window whose page is not ready kept its close".into());
    }
    if platform.commit_layout(owner, 1)? {
        failures.push("the close of the window left its layout 1 open after the step of the close");
    }
    let closing = Ok(close.data.clone());
    close.end_natives(closing)?;
    begin(platform, owner, 2)?;
    drain_ui_queue(platform)?;
    if !platform.commit_layout(owner, 2)? {
        failures.push(
            "a work that the destruction of the window queued cancelled the layout 2 that a later window began at the handle of the closed window",
        );
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

const TESTS: &[MainTest] = &[(
    "the_close_of_a_window_cancels_its_layout_in_the_step_of_the_close",
    the_close_of_a_window_cancels_its_layout_in_the_step_of_the_close,
)];

pub fn main() {
    main_thread::run(TESTS);
}
