//! The layout that a frame of a window without a main page opens ends with the next preparation of the window, and a closed window
//! begins none (docs/spec/hosts.md#native-views). The tests run on the real platform: a real window and its layout transactions, which
//! take the commit of the ticket of an open layout and refuse the commit of a ticket whose layout was cancelled; the fixture framework
//! declares that its windows have no main page. The native layout runs only on the main thread, so this target runs its tests on the
//! main thread of its process (`harness = false`). The same cases run in the Go host. The target exists on every system, because Cargo
//! declares a test target for all of them, and holds its tests only on Linux, where xvfb-run gives it the display.

#[cfg(not(target_os = "linux"))]
fn main() {
    soksak_host_test_support::main_thread::run(&[]);
}

#[cfg(target_os = "linux")]
mod scenarios {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use serde_json::json;
    use soksak_host::framework::{Manager, Window};
    use soksak_host::platform::{self, Handle};
    use soksak_host::surface_elements::open_layout;
    use soksak_host::surfaces::{SyncRequest, sync};
    use soksak_host::windows::{WindowData, Windows, register_records};

    use soksak_host_test_support::main_thread::{self, MainTest};
    use soksak_host_test_support::platform::window_close_layout::TitledWindow;
    use soksak_host_test_support::test_framework::{
        FixtureFrontend, application_without_main_page,
    };

    /// A preparation with the title bar height titlebar and no surface.
    fn preparation(titlebar: f64) -> Result<SyncRequest, String> {
        serde_json::from_value(json!({
            "settled": true, "declarations": [], "surfaces": [], "titlebar": titlebar,
            "viewport": {"width": 400, "height": 300},
        }))
        .map_err(|error| format!("the preparation: {error}"))
    }

    /// The registered window of a framework without a main page whose native window is owner, with its records.
    fn registered(owner: Handle) -> (Window, Arc<WindowData>) {
        let app = application_without_main_page();
        let window = app.window_of(Arc::new(FixtureFrontend::with_native_workbench(owner)));
        let records = Arc::new(WindowData::default());
        let windows = Windows::default();
        register_records(&windows, window.label(), Arc::clone(&records));
        app.manage(windows);
        (window, records)
    }

    // A frame that opened the layout of its window holds the frames of the window until a preparation takes the layout over, so a
    // preparation that fails before its layout begins cancels the opened layout, and the frame after it is not held
    // (docs/spec/hosts.md#native-views).
    // contract: surface-layout.frame-opened-layout-ends-with-a-preparation
    fn a_preparation_that_fails_cancels_the_layout_that_a_frame_opened() -> Result<(), String> {
        let platform = platform::current()?;
        let native = TitledWindow::new()?;
        let owner = native.handle();
        let (window, _) = registered(owner);
        let mut failures = Vec::new();
        for attempt in ["first", "second"] {
            let ticket = open_layout(&window)?;
            // A title bar outside its range fails the preparation before its layout begins.
            if sync(&window, preparation(1.0)?).is_ok() {
                return Err(format!(
                    "the {attempt} preparation with an invalid title bar succeeded"
                ));
            }
            if platform.commit_layout(owner, ticket)? {
                failures.push(format!(
                    "the {attempt} failed preparation left the opened layout {ticket} holding the frames of the window"
                ));
            }
        }
        platform.cancel_layout(owner)?;
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }

    // The close of a window cancels the layouts that it began, and its workbench commits none after the close, so a preparation that
    // reaches the main thread after the close begins no layout: that layout would stay open and hold the layouts and the frames of every
    // other window (docs/spec/hosts.md#native-views).
    // contract: surface-layout.closed-window-begins-no-layout
    fn a_preparation_of_a_closed_window_begins_no_layout() -> Result<(), String> {
        let platform = platform::current()?;
        let native = TitledWindow::new()?;
        let owner = native.handle();
        let (window, records) = registered(owner);
        records.closing.store(true, Ordering::Relaxed);
        let prepared = sync(&window, preparation(40.0)?);
        // A preparation that began a layout would have opened the transaction of ticket 1, whose commit the native layer takes.
        let began = platform.commit_layout(owner, 1)?;
        platform.cancel_layout(owner)?;
        match prepared {
            Ok(_) => Err("the preparation of a closed window succeeded".into()),
            Err(_) if began => Err("the preparation of a closed window began a layout".into()),
            Err(error) if error != "project window is closed" => Err(format!(
                "the preparation of a closed window ended with {error}, not that the window closed"
            )),
            Err(_) => Ok(()),
        }
    }

    const TESTS: &[MainTest] = &[
        (
            "a_preparation_that_fails_cancels_the_layout_that_a_frame_opened",
            a_preparation_that_fails_cancels_the_layout_that_a_frame_opened,
        ),
        (
            "a_preparation_of_a_closed_window_begins_no_layout",
            a_preparation_of_a_closed_window_begins_no_layout,
        ),
    ];

    pub fn main() {
        main_thread::run(TESTS);
    }
}

#[cfg(target_os = "linux")]
fn main() {
    scenarios::main();
}
