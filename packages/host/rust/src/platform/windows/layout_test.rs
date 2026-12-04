use super::*;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::RECT;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage,
};

use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;
use crate::platform::windows::window::set_cloaked;
use crate::platform::windows::window::tests::{TestWindow, load_page};

/// The longest time that a test waits for a presentation; a wait that ends later is a failure of the test.
const WAIT: Duration = Duration::from_secs(10);

/// Runs the messages of the test thread until ended holds or the test waited WAIT, and tells whether ended holds.
fn run_until(ended: &Cell<bool>) -> bool {
    let start = Instant::now();
    while !ended.get() && start.elapsed() < WAIT {
        // The wait returns at the next message of the thread or after the rest of the time, so the loop takes no turn without one.
        let rest = WAIT.saturating_sub(start.elapsed()).as_millis() as u32;
        unsafe { MsgWaitForMultipleObjects(None, false, rest, QS_ALLINPUT) };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _translated = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
    ended.get()
}

/// A window shown cloaked with a main web view that loaded a page: the web view draws its frames while the test puts nothing on the
/// screen.
fn shown_main_page() -> (TestWindow, TestWebview) {
    let window = TestWindow::new();
    set_cloaked(window.handle(), true).expect("the test window was not cloaked");
    let _was_shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
    let main = TestWebview::new(&window);
    unsafe {
        main.0.SetBounds(RECT {
            left: 0,
            top: 0,
            right: 200,
            bottom: 200,
        })
    }
    .expect("the web view was not placed");
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    load_page(&main);
    (window, main)
}

fn platform_view(main: &TestWebview) -> PlatformWebview {
    PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: main.id() as *mut std::ffi::c_void,
        window: std::ptr::null_mut(),
    }
}

// contract: platform.windows.presentation.waits-for-the-frames-of-the-page
#[test]
fn the_presentation_wait_ends_after_the_frames_of_the_page() {
    let (_window, main) = shown_main_page();
    let presented = Rc::new(Cell::new(false));
    let noting = presented.clone();
    after_presentation(&platform_view(&main), Box::new(move || noting.set(true)))
        .expect("the wait did not start");
    assert!(run_until(&presented), "the page presented no frame");
}

// contract: platform.windows.presentation.waits-for-the-frames-of-the-page
#[test]
fn the_drawing_wait_ends_after_the_frames_of_the_page() {
    let (window, _main) = shown_main_page();
    let answered = Rc::new(Cell::new(false));
    let noting = answered.clone();
    after_drawn(
        window.handle(),
        1,
        Box::new(move |result| {
            assert_eq!(result, Ok(()));
            noting.set(true);
        }),
    )
    .expect("the wait did not start");
    assert!(run_until(&answered), "the page presented no frame");
}

// contract: platform.windows.presentation.waits-need-a-main-web-view
#[test]
fn the_presentation_waits_need_a_main_web_view() {
    let window = TestWindow::new();
    let view = TestWebview::new(&window);
    assert!(after_presentation(&platform_view(&view), Box::new(|| {})).is_err());
    assert!(after_drawn(window.handle(), 1, Box::new(|_| {})).is_err());
    assert!(main_presentation(&platform_view(&view)).is_err());
}

// contract: platform.windows.presentation.settled-wait-takes-the-presentation
#[test]
fn the_settled_wait_takes_the_main_presentation() {
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    let present = main_presentation(&platform_view(&main)).expect("no presentation");
    assert!(holds_presentation(present));
    assert!(after_settled(window.handle(), present, Box::new(|_| {})).is_err());
    assert!(!holds_presentation(present));
}
