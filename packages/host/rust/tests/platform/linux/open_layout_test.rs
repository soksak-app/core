//! The layout that a frame of a window without a main page opens ends with the next preparation of the window, a closed window
//! begins none, and a preparation gives its window overlays to the window composition of the window (docs/spec/hosts.md#native-views).
//! The tests run on the real platform: a real window and its layout transactions, which take the commit of the ticket of an open
//! layout and refuse the commit of a ticket whose layout was cancelled, and the native view of the window, which holds its surface
//! hosts; the fixture framework declares that its windows have no main page. The native layout runs only on the main thread, so this target runs its tests on the
//! main thread of its process (`harness = false`). The same cases run in the Go host. The target exists on every system, because Cargo
//! declares a test target for all of them, and holds its tests only on Linux, where xvfb-run gives it the display.

#[cfg(not(target_os = "linux"))]
fn main() {
    soksak_host_test_support::main_thread::run(&[]);
}

#[cfg(target_os = "linux")]
mod scenarios {
    use std::ffi::{c_int, c_void};
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use serde_json::json;
    use soksak_host::framework::{Manager, Window};
    use soksak_host::platform::{self, Handle};
    use soksak_host::sidecars::WindowSidecars;
    use soksak_host::surface_elements::open_layout;
    use soksak_host::surfaces::{SyncRequest, sync};
    use soksak_host::windows::{WindowData, Windows, register_records};

    use soksak_host_test_support::folder::Folder;
    use soksak_host_test_support::main_thread::{self, MainTest};
    use soksak_host_test_support::platform::window_close_layout::TitledWindow;
    use soksak_host_test_support::test_framework::{
        FixtureFrontend, application_without_main_page,
    };

    // The native view of a window without a main web view (webview_geometry.h) and the input region that the native library keeps
    // for a GdkWindow: whether a point in the coordinates of the window is in it.
    unsafe extern "C" {
        fn main_sp_window_native_view(window: usize) -> *mut c_void;
        fn sp_window_input_holds(window: *mut c_void, x: c_int, y: c_int) -> bool;
    }

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_bin_get_child(bin: *mut c_void) -> *mut c_void;
        fn gtk_box_pack_start(
            container: *mut c_void,
            child: *mut c_void,
            expand: c_int,
            fill: c_int,
            padding: u32,
        );
        fn gtk_widget_show(widget: *mut c_void);
        fn gtk_widget_get_realized(widget: *mut c_void) -> c_int;
        fn gtk_widget_get_parent_window(widget: *mut c_void) -> *mut c_void;
    }

    #[link(name = "glib-2.0")]
    unsafe extern "C" {
        fn g_main_context_iteration(context: *mut c_void, may_block: c_int) -> c_int;
    }

    /// A preparation with the title bar height titlebar and no surface.
    fn preparation(titlebar: f64) -> Result<SyncRequest, String> {
        with_overlays(titlebar, json!([]))
    }

    /// A preparation with the title bar height titlebar, the window overlays overlays and no surface.
    fn with_overlays(titlebar: f64, overlays: serde_json::Value) -> Result<SyncRequest, String> {
        serde_json::from_value(json!({
            "settled": true, "declarations": [], "overlays": overlays, "surfaces": [], "titlebar": titlebar,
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
    // contract: surface-layout.linux-frame-opened-layout-ends-with-a-preparation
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
    // contract: surface-layout.linux-closed-window-begins-no-layout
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

    // The workbench of a window without a main page draws below the window composition of the window (decision K2 of
    // docs/spec/hosts.md#gpuikit-decisions), so a preparation gives its window overlays to that composition, whose container of the
    // surface hosts then leaves the pointer inside each visible overlay to the workbench, and the next preparation replaces them.
    // contract: surface-layout.window-overlays-without-a-main-page
    fn a_preparation_gives_its_window_overlays_to_a_window_without_a_main_page()
    -> Result<(), String> {
        let platform = platform::current()?;
        let native = TitledWindow::new()?;
        let owner = native.handle();
        // The framework puts the native view of the window into the window, as the composition window of the gpuikit host does.
        // SAFETY: owner is the live GtkWindow of the test, whose child is the vertical box of the native test interface.
        unsafe {
            let view = main_sp_window_native_view(owner);
            gtk_box_pack_start(gtk_bin_get_child(owner as *mut c_void), view, 1, 1, 0);
            gtk_widget_show(view);
        }
        let store = Folder::new();
        let surface = platform.create_surface(owner)?;
        let placed = (|| -> Result<[bool; 4], String> {
            platform.place_surface(surface, 20.0, 30.0, 100.0, 60.0)?;
            platform.set_surface_hidden_handle(surface, false)?;
            // SAFETY: surface is the GtkFixed of a live surface host, and this thread runs the default main context.
            while unsafe { gtk_widget_get_realized(surface as *mut c_void) } == 0 {
                unsafe { g_main_context_iteration(std::ptr::null_mut(), 1) };
            }
            // The container of the surface hosts fills the GdkWindow whose input region the library sets from the window overlays.
            // SAFETY: the surface host is realized, so its parent window is the window of the container.
            let layer = unsafe { gtk_widget_get_parent_window(surface as *mut c_void) };
            if layer.is_null() {
                return Err("the container of the surface hosts has no window".into());
            }
            // SAFETY: layer is the live GdkWindow of the container.
            let hosts_take = |x: c_int, y: c_int| unsafe { sp_window_input_holds(layer, x, y) };
            // A preparation that begins its layout reads the states of the start of a host, the registry of the windows, the
            // exposure and the sidecars of the windows.
            let app = application_without_main_page();
            let window = app.window_of(Arc::new(FixtureFrontend::with_native_workbench(owner)));
            soksak_host::manage_start_state(&app);
            register_records(
                &app.state::<Windows>(),
                window.label(),
                Arc::new(WindowData::default()),
            );
            app.manage(WindowSidecars::new(&[], store.path().to_path_buf())?);
            let before = hosts_take(40, 50);
            let overlay = json!([
                {"x": 30, "y": 40, "w": 20, "h": 20, "visible": true, "cut": false},
                {"x": 70, "y": 40, "w": 20, "h": 20, "visible": false, "cut": false},
            ]);
            sync(&window, with_overlays(40.0, overlay)?)?;
            platform.cancel_layout(owner)?;
            let given = [hosts_take(40, 50), hosts_take(80, 50)];
            sync(&window, preparation(40.0)?)?;
            platform.cancel_layout(owner)?;
            Ok([before, given[0], given[1], hosts_take(40, 50)])
        })();
        platform.close_surface(surface)?;
        match placed? {
            [true, false, true, true] => Ok(()),
            answers => Err(format!(
                "the surface hosts take the pointer {answers:?} before the overlays, in the visible overlay, in the hidden overlay \
                 and after a preparation without overlays; want [true, false, true, true]"
            )),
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
        (
            "a_preparation_gives_its_window_overlays_to_a_window_without_a_main_page",
            a_preparation_gives_its_window_overlays_to_a_window_without_a_main_page,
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
