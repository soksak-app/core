//! The scenarios of tests/window_close_layout_test.rs on Linux: the close of a window and its layout transactions on the real
//! platform. The window comes from the native test interface (surface_drawing.rs), and the main queue of the UI works is the UI queue
//! of the shared native library on the default GLib main context.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use soksak_host::platform::{self, Handle, Platform};
use soksak_host::windows::{WindowClose, WindowData};

use super::surface_drawing::{self, MainWindow};
use crate::main_thread::{self, MainTest};

/// A window with the title bar of a framework window, which closes and ends the native test interface when the value is dropped.
pub struct TitledWindow(Option<MainWindow>);

impl TitledWindow {
    pub fn new() -> Result<TitledWindow, String> {
        surface_drawing::create_titled_window(400.0, 300.0).map(|window| TitledWindow(Some(window)))
    }

    pub fn handle(&self) -> Handle {
        self.0.as_ref().map_or(0, MainWindow::address)
    }
}

impl Drop for TitledWindow {
    fn drop(&mut self) {
        if let Some(window) = self.0.take()
            && let Err(error) = surface_drawing::close_window(window)
        {
            eprintln!("close the window: {error}");
        }
        if let Err(error) = surface_drawing::end_native_test() {
            eprintln!("end the native test interface: {error}");
        }
    }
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
// release would cancel the transaction of a later window that the system placed at the same address
// (docs/spec/native-surfaces.md#layout-transaction). The native window of the test stays open after the close, so its address stands
// for that later window, and the UI queue holds the works that the destruction of the window queued until that window began its
// layout, because the test runs on the main thread and runs the default main context only after that begin.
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
    surface_drawing::drain_ui_queue();
    if !platform.commit_layout(owner, 2)? {
        failures.push(
            "a work that the destruction of the window queued cancelled the layout 2 that a later window began at the address of the closed window",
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
