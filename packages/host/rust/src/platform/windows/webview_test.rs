use super::*;

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc;

use ::windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::System::Threading::{
    INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    TranslateMessage,
};
use ::windows::core::{HSTRING, PCWSTR};
use webview2_com::Microsoft::Web::WebView2::Win32::CreateCoreWebView2EnvironmentWithOptions;
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
};

use crate::platform::windows::window::tests::{TestWindow, dark_caption, hold_desktop};

/// The test web views of the thread: the number that are open and a handle of each browser process that ran one, which the close of
/// the last one waits for.
#[derive(Default)]
struct TestWebviews {
    open: usize,
    browsers: HashMap<u32, HANDLE>,
}

thread_local! {
    static TEST_WEBVIEWS: RefCell<TestWebviews> = RefCell::default();
}

/// The user data folder of the WebView2 environments of the test process, a temporary folder of its own, so no other process shares
/// the browser process of its test web views.
fn user_data_folder() -> PathBuf {
    std::env::temp_dir().join(format!("soksak-test-webview2-{}", std::process::id()))
}

/// A WebView2 that a test creates in window on its thread, as a framework creates the web view of its window. The test closes it.
/// The web views of a test process share one browser process. WebView2 ends a browser process some seconds after its last
/// controller closed, so the drop of the last test web view of the thread waits for that end, and the test leaves no process of
/// WebView2 running (docs/spec/hosts.md).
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
        let folder = user_data_folder();
        std::fs::create_dir_all(&folder).unwrap_or_else(|error| {
            panic!(
                "the user data folder of WebView2 {}: {error}",
                folder.display()
            )
        });
        let data = HSTRING::from(folder.as_os_str());
        let (sent, environment) = mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                unsafe {
                    CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, None, &handler)
                }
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
        let web = Self(
            controller
                .recv()
                .expect("the controller did not arrive")
                .expect("the WebView2 controller is missing"),
        );
        TEST_WEBVIEWS.with(|webviews| webviews.borrow_mut().open += 1);
        let mut browser = 0u32;
        unsafe {
            web.0
                .CoreWebView2()
                .expect("the core of the test web view")
                .BrowserProcessId(&mut browser)
        }
        .expect("the browser process of the test web view");
        if !TEST_WEBVIEWS.with(|webviews| webviews.borrow().browsers.contains_key(&browser)) {
            // The handle opens while the web view runs in the process, so the process exists and its identifier names no later
            // process.
            let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, browser) }
                .unwrap_or_else(|error| {
                    panic!("the browser process {browser} of WebView2: {error}")
                });
            TEST_WEBVIEWS.with(|webviews| webviews.borrow_mut().browsers.insert(browser, process));
        }
        web
    }

    /// The identity of the web view, as view_id reads it.
    pub(in crate::platform) fn id(&self) -> Handle {
        self.0.as_raw() as Handle
    }
}

impl Drop for TestWebview {
    fn drop(&mut self) {
        let mut failures = Vec::new();
        if let Err(error) = unsafe { self.0.Close() } {
            failures.push(format!("the test web view did not close: {error}"));
        }
        let browsers = TEST_WEBVIEWS.with(|webviews| {
            let mut webviews = webviews.borrow_mut();
            webviews.open -= 1;
            if webviews.open == 0 {
                std::mem::take(&mut webviews.browsers)
            } else {
                HashMap::new()
            }
        });
        let last = !browsers.is_empty();
        // The signal of the handle of a browser process is the event of its end, so the wait has no bound of its own: the runner
        // limits the test, and the identifier written before the wait names a process that stays. The messages of the thread run
        // meanwhile, so the close of the controllers completes.
        for (browser, process) in browsers {
            // The line goes to the standard error of the process, not to the output of the test that the harness keeps until the
            // test ends.
            if let Err(error) = writeln!(
                std::io::stderr(),
                "the close of the last test web view waits for the WebView2 browser process {browser}"
            ) {
                failures.push(format!(
                    "the line of the wait for the browser process {browser} was not written: {error}"
                ));
            }
            while unsafe {
                MsgWaitForMultipleObjects(Some(&[process]), false, INFINITE, QS_ALLINPUT)
            } != WAIT_OBJECT_0
            {
                let mut message = MSG::default();
                while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                    // default: the answer of TranslateMessage tells only whether the message was a key that gave a character.
                    let _translated = unsafe { TranslateMessage(&message) };
                    unsafe { DispatchMessageW(&message) };
                }
            }
            if let Err(error) = unsafe { CloseHandle(process) } {
                failures.push(format!(
                    "the handle of the browser process {browser}: {error}"
                ));
            }
        }
        if last && let Err(error) = std::fs::remove_dir_all(user_data_folder()) {
            failures.push(format!(
                "the user data folder of WebView2 {}: {error}",
                user_data_folder().display()
            ));
        }
        if failures.is_empty() {
            return;
        }
        // A test that already fails unwinds through this drop, and a second panic would abort the run, so its failure is written.
        if std::thread::panicking() {
            eprintln!("{}", failures.join("; "));
        } else {
            panic!("{}", failures.join("; "));
        }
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
