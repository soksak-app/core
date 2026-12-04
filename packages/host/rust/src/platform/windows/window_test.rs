use super::*;

use ::windows::Win32::Foundation::{E_INVALIDARG, HWND, RECT};
use ::windows::Win32::Graphics::Dwm::{
    DWM_CLOAKED_APP, DWMWA_CLOAKED, DWMWA_TRANSITIONS_FORCEDISABLED, DwmGetWindowAttribute,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, IsWindow, IsWindowVisible, SW_SHOWNOACTIVATE,
    ShowWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
};
use ::windows::core::w;

use std::sync::mpsc;

use webview2_com::NavigationCompletedEventHandler;

use crate::platform::Handle;
use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;

/// A hidden top-level window that a test creates on its thread and that ends with the test.
pub(in crate::platform) struct TestWindow(pub(in crate::platform) HWND);

impl TestWindow {
    pub(in crate::platform) fn new() -> Self {
        // The system registers the class STATIC for every process, so the test registers no class of its own.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("soksak test window"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                640,
                480,
                None,
                None,
                None,
                None,
            )
        }
        .expect("the test window was not created");
        Self(window)
    }

    pub(in crate::platform) fn handle(&self) -> Handle {
        self.0.0 as Handle
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // A test that destroyed its window already leaves nothing to destroy.
        if unsafe { IsWindow(Some(self.0)) }.as_bool() {
            unsafe { DestroyWindow(self.0) }.expect("the test window was not destroyed");
        }
    }
}

// contract: platform.windows.window.resize-animation-needs-no-process-setting
#[test]
fn the_instant_resize_changes_nothing_for_the_process() {
    assert_eq!(instant_window_resize(), Ok(()));
}

// contract: platform.windows.window.preparation-turns-transitions-off
#[test]
fn the_preparation_turns_the_transitions_off_before_the_first_show() {
    let window = TestWindow::new();
    assert_eq!(prepare(window.handle()), Ok(()));
    assert!(!unsafe { IsWindowVisible(window.0) }.as_bool());
    // The desktop window manager accepts the attribute only from DwmSetWindowAttribute: DwmGetWindowAttribute refuses it with
    // E_INVALIDARG also after the set, so the accepted set is the state that the test reads.
    let mut value = 0i32;
    let read = unsafe {
        DwmGetWindowAttribute(
            window.0,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw mut value).cast(),
            std::mem::size_of::<i32>() as u32,
        )
    };
    assert_eq!(read.map_err(|e| e.code()), Err(E_INVALIDARG));
}

// contract: platform.windows.window.preparation-turns-transitions-off
#[test]
fn the_preparation_of_a_gone_window_names_the_hresult() {
    let window = TestWindow::new();
    let gone = window.handle();
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    let failure = prepare(gone).expect_err("a destroyed window was prepared");
    assert!(
        failure.starts_with(
            "window preparation: DwmSetWindowAttribute(DWMWA_TRANSITIONS_FORCEDISABLED): "
        ),
        "{failure}"
    );
}

/// Reads the cloak state of window, DWMWA_CLOAKED: 0 for a window that is not cloaked.
pub(in crate::platform) fn cloaked(window: HWND) -> u32 {
    let mut value = 0u32;
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut value).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    }
    .expect("the cloak of the test window was not read");
    value
}

/// Shows window cloaked, so the test puts nothing on the screen while the window counts as shown.
fn show_cloaked(window: &TestWindow) {
    set_cloaked(window.handle(), true).expect("the test window was not cloaked");
    let _was_shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
#[test]
fn a_new_window_is_centered_in_the_work_area() {
    let work = RECT {
        left: 100,
        top: 40,
        right: 2020,
        bottom: 1080,
    };
    assert_eq!(centered_origin(&work, 1200, 760), (460, 180));
    // A window higher than the work area keeps its top edge in the work area, so its caption stays in reach.
    let small = RECT {
        left: 0,
        top: 0,
        right: 800,
        bottom: 600,
    };
    assert_eq!(centered_origin(&small, 1000, 900), (-100, 0));
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
#[test]
fn a_new_window_takes_the_work_area_of_the_front_window() {
    let front = TestWindow::new();
    show_cloaked(&front);
    let window = TestWindow::new();
    assert_eq!(place_new_window(window.handle()), Ok(()));
    assert!(!unsafe { IsWindowVisible(window.0) }.as_bool());
    let work = work_area(placement_monitor(Some(front.0))).expect("no work area");
    let frame = window_rect(window.0).expect("no frame");
    let origin = centered_origin(&work, frame.right - frame.left, frame.bottom - frame.top);
    assert_eq!((frame.left, frame.top), origin);
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
#[test]
fn the_front_window_is_a_shown_window_of_this_process() {
    let front = TestWindow::new();
    show_cloaked(&front);
    let hidden = TestWindow::new();
    let found = front_window(hidden.0)
        .expect("the windows were not enumerated")
        .expect("the process shows no window");
    assert_ne!(found, hidden.0);
    assert!(unsafe { IsWindowVisible(found) }.as_bool());
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn a_cloaked_window_is_cloaked_by_the_application() {
    let window = TestWindow::new();
    assert_eq!(set_cloaked(window.handle(), true), Ok(()));
    assert_eq!(cloaked(window.0), DWM_CLOAKED_APP);
    assert_eq!(set_cloaked(window.handle(), false), Ok(()));
    assert_eq!(cloaked(window.0), 0);
}

/// Loads a page in the web view and runs the messages of the test thread until the navigation completed.
fn load_page(view: &TestWebview) {
    let core = unsafe { view.0.CoreWebView2() }.expect("the test web view has no core");
    let (sent, completed) = mpsc::channel();
    let handler = NavigationCompletedEventHandler::create(Box::new(move |_, _| {
        // The test waits for one completion; a later one finds no receiver and changes nothing.
        let _received = sent.send(());
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { core.add_NavigationCompleted(&handler, &mut token) }
        .expect("the test did not subscribe to the load");
    unsafe { core.NavigateToString(w!("<p>loaded</p>")) }.expect("the page did not start");
    webview2_com::wait_with_pump(completed).expect("the load did not complete");
    unsafe { core.remove_NavigationCompleted(token) }.expect("the subscription did not end");
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn the_reveal_waits_for_the_first_load_of_the_main_web_view() {
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    assert_eq!(reveal_after_load(window.handle()), Ok(()));
    assert_eq!(cloaked(window.0), DWM_CLOAKED_APP);
    // A second reveal while the first one waits changes nothing.
    assert_eq!(reveal_after_load(window.handle()), Ok(()));
    load_page(&main);
    assert_eq!(cloaked(window.0), 0);
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn a_reveal_after_the_first_load_hides_nothing() {
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    load_page(&main);
    assert_eq!(reveal_after_load(window.handle()), Ok(()));
    assert_eq!(cloaked(window.0), 0);
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn a_reveal_needs_a_main_web_view() {
    let window = TestWindow::new();
    assert_eq!(
        reveal_after_load(window.handle()),
        Err(format!(
            "window reveal: the window {:#x} has no web view",
            window.handle()
        ))
    );
}

// contract: platform.windows.window.handle-is-the-framework-hwnd
#[test]
fn the_handle_of_a_window_is_its_hwnd() {
    let window = TestWindow::new();
    assert_eq!(native_handle(window.0.0), Ok(window.handle()));
}

// contract: platform.windows.window.handle-is-the-framework-hwnd
#[test]
fn an_address_that_names_no_window_has_no_handle() {
    let window = TestWindow::new();
    let gone = window.0.0;
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    assert_eq!(
        native_handle(gone),
        Err(format!("native window handle: {gone:p} is no window"))
    );
    assert_eq!(
        native_handle(std::ptr::null_mut()),
        Err(format!(
            "native window handle: {:p} is no window",
            std::ptr::null_mut::<std::ffi::c_void>()
        ))
    );
}
