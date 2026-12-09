use super::*;

use std::sync::mpsc;

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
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

/// The window of the native view of window, which the test requires.
fn native_view_window(window: Handle) -> HWND {
    HWND(native_view(window).expect("the window has no native view") as *mut c_void)
}

// contract: platform.windows.native-view.hidden-child-of-its-window
#[test]
fn the_native_view_is_a_hidden_child_of_its_window() {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetParent, GetWindowLongPtrW, WS_VISIBLE,
    };
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let view = native_view_window(window.handle());
    assert_eq!(
        unsafe { GetParent(view) }.ok(),
        Some(window.0),
        "the native view {view:?} is no child of its window"
    );
    assert_eq!(
        (unsafe { GetWindowLongPtrW(view, GWL_STYLE) }) as u32 & WS_VISIBLE.0,
        0,
        "the native view shows before the framework placed it"
    );
}

// contract: platform.windows.native-view.one-view-for-each-window
#[test]
fn the_native_view_of_a_window_is_one_view() {
    use ::windows::Win32::UI::WindowsAndMessaging::SetParent;
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let first = native_view_window(window.handle());
    assert_eq!(native_view_window(window.handle()), first);
    // The framework moves the view into a child window of the window, its content, which the native view of another window that
    // moves into the window stands for.
    let other = TestWindow::new();
    let content = native_view_window(other.handle());
    unsafe { SetParent(content, Some(window.0)) }.expect("the content did not move");
    unsafe { SetParent(first, Some(content)) }.expect("the native view did not move");
    assert_eq!(
        native_view_window(window.handle()),
        first,
        "the native view after the move is another view"
    );
}

// contract: platform.windows.native-view.one-view-for-each-window
#[test]
fn a_destroyed_native_view_is_made_again() {
    use ::windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let first = native_view_window(window.handle());
    unsafe { DestroyWindow(first) }.expect("the native view was not destroyed");
    let again = native_view_window(window.handle());
    assert!(
        unsafe { IsWindow(Some(again)) }.as_bool(),
        "the native view {again:?} is a destroyed window"
    );
}

// contract: platform.windows.native-view.takes-no-pointer
#[test]
fn the_native_view_leaves_the_pointer_to_the_window_under_it() {
    use ::windows::Win32::Foundation::{LPARAM, WPARAM};
    use ::windows::Win32::UI::WindowsAndMessaging::{HTTRANSPARENT, SendMessageW, WM_NCHITTEST};
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let view = native_view_window(window.handle());
    let hit = unsafe { SendMessageW(view, WM_NCHITTEST, Some(WPARAM(0)), Some(LPARAM(0))) };
    assert_eq!(
        hit.0,
        HTTRANSPARENT as isize,
        "the hit test of the native view did not answer HTTRANSPARENT"
    );
}

// contract: platform.windows.native-view.hidden-child-of-its-window
#[test]
fn a_destroyed_window_has_no_native_view() {
    use ::windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let handle = window.handle();
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    let refused = native_view(handle).expect_err("a destroyed window has a native view");
    assert!(
        refused.contains("names no window"),
        "the native view answered {refused}"
    );
}
