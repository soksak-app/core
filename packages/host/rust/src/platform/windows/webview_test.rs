use super::*;

use std::sync::mpsc;

use ::windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0, WAIT_TIMEOUT};
use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use webview2_com::Microsoft::Web::WebView2::Win32::CreateCoreWebView2Environment;
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
};

use crate::platform::windows::window::tests::{TestWindow, dark_caption, hold_desktop};

/// A WebView2 that a test creates in window on its thread, as a framework creates the web view of its window. The test closes it.
pub(in crate::platform) struct TestWebview(pub(in crate::platform) ICoreWebView2Controller);

impl TestWebview {
    pub(in crate::platform) fn new(window: &TestWindow) -> Self {
        Self::in_parent(window.0)
    }

    /// A WebView2 whose controller lies in parent, such as the document web view of a surface host.
    pub(in crate::platform) fn in_parent(parent: HWND) -> Self {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .expect("COM did not start on the test thread");
        let (sent, environment) = mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(|handler| {
                unsafe { CreateCoreWebView2Environment(&handler) }
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |result, environment| {
                result?;
                sent.send(environment)
                    .expect("the test stopped waiting for its environment");
                Ok(())
            }),
        )
        .expect("the WebView2 environment was not created");
        let environment = environment
            .recv()
            .expect("the environment did not arrive")
            .expect("the WebView2 environment is missing");
        let (sent, controller) = mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                unsafe { environment.CreateCoreWebView2Controller(parent, &handler) }
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |result, controller| {
                result?;
                sent.send(controller)
                    .expect("the test stopped waiting for its controller");
                Ok(())
            }),
        )
        .expect("the WebView2 controller was not created");
        Self(
            controller
                .recv()
                .expect("the controller did not arrive")
                .expect("the WebView2 controller is missing"),
        )
    }

    /// The identity of the web view, as view_id reads it.
    pub(in crate::platform) fn id(&self) -> Handle {
        self.0.as_raw() as Handle
    }
}

impl Drop for TestWebview {
    fn drop(&mut self) {
        unsafe { self.0.Close() }.expect("the test web view did not close");
    }
}

/// Registers web as the main web view of window with queue as its input queue, as set_main registers a web view whose queue sends
/// its calls through the DevTools protocol of the web view.
pub(in crate::platform) fn register_with_queue(
    window: &TestWindow,
    web: &TestWebview,
    queue: InputQueue,
) {
    let view = Rc::new(View {
        window: window.0,
        controller: web.0.clone(),
        queue,
        presses: RefCell::default(),
        loaded: Cell::default(),
        reveal_pending: Cell::default(),
        reveal_waits: RefCell::default(),
        notices: Default::default(),
        marked: RefCell::default(),
        page_process: Cell::default(),
        page_reads: Cell::default(),
        processes: RefCell::default(),
    });
    VIEWS.with(|views| views.borrow_mut().insert(window.handle(), view));
}

// contract: platform.windows.webview.identity-is-the-controller
#[test]
fn the_identity_of_a_web_view_is_its_controller() {
    let _desktop = hold_desktop();
    let mut controller = 0u8;
    let view = PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: (&raw mut controller).cast(),
        window: std::ptr::null_mut(),
    };
    assert_eq!(id(&view), Ok(view.controller as Handle));
}

// contract: platform.windows.webview.identity-is-the-controller
#[test]
fn a_web_view_without_a_controller_has_no_identity() {
    let _desktop = hold_desktop();
    let view = PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: std::ptr::null_mut(),
        window: std::ptr::null_mut(),
    };
    assert_eq!(
        id(&view),
        Err("webview identity: the web view has no controller".to_string())
    );
}

// contract: platform.windows.webview.main-web-view-takes-its-window
#[test]
fn the_main_web_view_takes_the_input_of_its_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    assert_eq!(set_main(window.handle(), main.id()), Ok(()));
    // The registration of the same web view again changes nothing.
    assert_eq!(set_main(window.handle(), main.id()), Ok(()));
    let view = view_of(window.handle()).expect("the window has no web view");
    assert_eq!(view.controller.as_raw() as Handle, main.id());
}

// A framework built on wry creates the controller in a container child window of its window, so the main web view belongs to the
// top-level window of its parent window, and the container is no window of a main web view.
// contract: platform.windows.webview.main-web-view-takes-its-window
#[test]
fn a_web_view_in_a_child_window_is_the_main_web_view_of_its_top_level_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let container = TestWindow::child_of(&window);
    let main = TestWebview::new(&container);
    assert_eq!(
        set_main(container.handle(), main.id()),
        Err(format!(
            "main webview identity: the web view {:#x} belongs to the window {:#x}, not to {:#x}",
            main.id(),
            window.handle(),
            container.handle()
        ))
    );
    assert_eq!(set_main(window.handle(), main.id()), Ok(()));
    let view = view_of(window.handle()).expect("the window has no web view");
    assert_eq!(view.controller.as_raw() as Handle, main.id());
}

// contract: platform.windows.webview.main-web-view-takes-its-window
#[test]
fn a_web_view_of_another_window_is_not_the_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let other = TestWindow::new();
    let main = TestWebview::new(&window);
    assert_eq!(
        set_main(other.handle(), main.id()),
        Err(format!(
            "main webview identity: the web view {:#x} belongs to the window {:#x}, not to {:#x}",
            main.id(),
            window.handle(),
            other.handle()
        ))
    );
    assert!(view_of(other.handle()).is_err());
}

// contract: platform.windows.webview.main-web-view-takes-its-window
#[test]
fn a_window_keeps_its_first_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    let second = TestWebview::new(&window);
    assert_eq!(set_main(window.handle(), main.id()), Ok(()));
    assert_eq!(
        set_main(window.handle(), second.id()),
        Err(format!(
            "main webview identity: the window {:#x} has the main web view {:#x}, not {:#x}",
            window.handle(),
            main.id(),
            second.id()
        ))
    );
}

// The close of the last test web view of the process waits until its browser process ended, so the test leaves no process of
// WebView2 running (docs/spec/hosts.md). The handle opens while the web view runs, so the process exists and its identifier names no
// later process; the read of its state after the close does not wait.
#[test]
fn the_close_of_the_last_test_web_view_ends_its_browser_process() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let first = TestWebview::new(&window);
    let second = TestWebview::new(&window);
    let mut browser = 0u32;
    unsafe {
        first
            .0
            .CoreWebView2()
            .unwrap()
            .BrowserProcessId(&mut browser)
    }
    .expect("the browser process of the test web view");
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, browser) }
        .expect("the handle of the browser process");
    drop(first);
    assert_eq!(
        unsafe { WaitForSingleObject(process, 0) },
        WAIT_TIMEOUT,
        "the browser process {browser} ended while a test web view still ran in it"
    );
    drop(second);
    let ended = unsafe { WaitForSingleObject(process, 0) };
    unsafe { CloseHandle(process) }.expect("the handle of the browser process was not closed");
    assert_eq!(
        ended, WAIT_OBJECT_0,
        "the browser process {browser} runs after the close of the last test web view"
    );
}

// contract: platform.windows.webview.main-web-view-takes-its-window
#[test]
fn a_main_web_view_needs_a_controller() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    assert_eq!(
        set_main(window.handle(), 0),
        Err("main webview identity: the web view has no controller".to_string())
    );
}

// contract: platform.windows.appearance.main-webview-takes-the-color-scheme
#[test]
fn the_appearance_of_a_web_view_without_a_controller_is_refused() {
    let _desktop = hold_desktop();
    let view = PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: std::ptr::null_mut(),
        window: std::ptr::null_mut(),
    };
    assert_eq!(
        set_main_appearance(&view, true),
        Err("the web view has no controller".to_string())
    );
}

// contract: platform.windows.webview.main-window-follows-the-appearance
#[test]
fn the_appearance_of_the_main_web_view_draws_the_caption_of_its_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    assert_eq!(set_main(window.handle(), main.id()), Ok(()));
    let view = PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: main.0.as_raw(),
        window: window.0.0,
    };
    for dark in [true, false] {
        assert_eq!(set_main_appearance(&view, dark), Ok(()));
        assert_eq!(dark_caption(window.0), i32::from(dark));
    }
}

// The Rust host fits each surface itself at the backing scale of the window, which is the DPI of the window over 96 on Windows: each
// edge moves inward to the nearest device pixel, so a region narrower than one device pixel has no size instead of a device pixel
// outside the region.
// contract: platform.windows.region-fit.moves-each-edge-inward-to-a-device-pixel
#[test]
fn the_fit_of_a_region_moves_each_edge_inward_to_a_device_pixel() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let dpi = unsafe { ::windows::Win32::UI::HiDpi::GetDpiForWindow(window.0) };
    assert_ne!(dpi, 0, "the test window has no DPI");
    for scale in [f64::from(dpi) / 96.0, 1.0, 1.25, 1.5, 2.0] {
        let inward = |value: f64, up: bool| {
            if up {
                (value * scale).ceil() / scale
            } else {
                (value * scale).floor() / scale
            }
        };
        let (x, y, w, h) = (10.3, 5.1, 100.6, 40.45);
        let (left, top) = (inward(x, true), inward(y, true));
        assert_eq!(
            crate::surfaces::aligned(x, y, w, h, scale),
            (
                left,
                top,
                inward(x + w, false) - left,
                inward(y + h, false) - top
            ),
            "the fit of ({x}, {y}, {w}, {h}) at the scale {scale}"
        );
        let narrow = 0.2 / scale;
        let (_, _, width, height) = crate::surfaces::aligned(3.1, 3.1, narrow, narrow, scale);
        assert_eq!(
            (width, height),
            (0.0, 0.0),
            "the fit of a region narrower than a device pixel at the scale {scale}"
        );
    }
}
