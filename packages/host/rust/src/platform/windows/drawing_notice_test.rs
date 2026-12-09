use super::*;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::RECT;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage,
};
use webview2_com::ExecuteScriptCompletedHandler;

use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;
use crate::platform::windows::window::set_cloaked;
use crate::platform::windows::window::tests::{TestWindow, hold_desktop, load_page};

/// Runs the messages of the test thread until ended holds or the test waited ten seconds, and tells whether ended holds.
fn run_until(ended: impl Fn() -> bool) -> bool {
    let wait = Duration::from_secs(10);
    let start = Instant::now();
    while !ended() && start.elapsed() < wait {
        // The wait returns at the next message of the thread or after the rest of the time, so the loop takes no turn without one.
        let rest = wait.saturating_sub(start.elapsed()).as_millis() as u32;
        unsafe { MsgWaitForMultipleObjects(None, false, rest, QS_ALLINPUT) };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _translated = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
    ended()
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

/// Posts the drawing notice of ticket from the page, as postDrawingNotice of the workbench posts it on WebView2.
fn post_notice(main: &TestWebview, ticket: u64) {
    let core = unsafe { main.0.CoreWebView2() }.expect("the test web view has no core");
    let script = ::windows::core::HSTRING::from(format!(
        "chrome.webview.postMessage({{surfaceDrawn: {ticket}}})"
    ));
    let handler = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
    unsafe { core.ExecuteScript(&script, &handler) }.expect("the notice was not posted");
}

// contract: platform.windows.presentation.drawing-wait-follows-the-notice
#[test]
fn the_drawing_notice_is_the_web_message_of_its_ticket() {
    let _desktop = hold_desktop();
    assert_eq!(drawn_ticket(r#"{"surfaceDrawn":7}"#), Some(Ok(7)));
    assert_eq!(drawn_ticket(r#"{"surfaceDrawn":0}"#), Some(Ok(0)));
    assert_eq!(drawn_ticket(r#""surfaceDrawn""#), None);
    assert_eq!(drawn_ticket(r#"{"call":"Workspace"}"#), None);
    assert_eq!(drawn_ticket("no JSON"), None);
}

// A notice whose ticket JSON cannot carry arrives with null, since the page wrote NaN or Infinity as null; it and any other
// value that is no ticket are refused with the message, never taken for a message of the framework (docs/spec/hosts.md#rules).
#[test]
fn a_drawing_notice_that_names_no_ticket_is_refused_with_its_message() {
    for message in [
        r#"{"surfaceDrawn":null}"#,
        r#"{"surfaceDrawn":"seven"}"#,
        r#"{"surfaceDrawn":-1}"#,
        r#"{"surfaceDrawn":1.5}"#,
    ] {
        assert_eq!(
            drawn_ticket(message),
            Some(Err(format!(
                "the drawing notice {message} names no whole number from 0 as its ticket"
            ))),
            "{message}"
        );
    }
}

// contract: platform.windows.presentation.drawing-wait-follows-the-notice
#[test]
fn the_drawing_wait_ends_at_the_presentation_after_the_notice() {
    let _desktop = hold_desktop();
    let (window, main) = shown_main_page();
    let answered = Rc::new(Cell::new(0));
    let noting = answered.clone();
    after_drawn(
        window.handle(),
        3,
        Box::new(move |result| {
            assert_eq!(result, Ok(()));
            noting.set(noting.get() + 1);
        }),
    )
    .expect("the wait did not start");
    post_notice(&main, 2);
    // The notice of another ticket ends no wait; the page has run its script once the notice of ticket 2 is recorded.
    let view =
        crate::platform::windows::webview::view_of(window.handle()).expect("no main web view");
    assert!(
        run_until(|| view.notices.drawn.borrow().contains(&2)),
        "the notice of ticket 2 did not arrive"
    );
    assert_eq!(answered.get(), 0);
    post_notice(&main, 3);
    assert!(
        run_until(|| answered.get() == 1),
        "the wait did not end after its notice"
    );
    // A notice that arrives before its wait ends the wait at the next presentation.
    post_notice(&main, 4);
    assert!(
        run_until(|| view.notices.drawn.borrow().contains(&4)),
        "the notice of ticket 4 did not arrive"
    );
    let early = Rc::new(Cell::new(false));
    let noting = early.clone();
    after_drawn(
        window.handle(),
        4,
        Box::new(move |result| {
            assert_eq!(result, Ok(()));
            noting.set(true);
        }),
    )
    .expect("the wait did not start");
    assert!(
        run_until(|| early.get()),
        "the wait of a noticed ticket did not end"
    );
}

// contract: platform.windows.presentation.drawing-wait-follows-the-notice
#[test]
fn the_close_of_the_window_ends_the_drawing_wait() {
    let _desktop = hold_desktop();
    let (window, main) = shown_main_page();
    let answer = Rc::new(RefCell::new(None));
    let noting = answer.clone();
    after_drawn(
        window.handle(),
        5,
        Box::new(move |result| *noting.borrow_mut() = Some(result)),
    )
    .expect("the wait did not start");
    // The web view closes before its window, as a framework closes it, and the destruction of the window ends the wait.
    drop(main);
    drop(window);
    assert_eq!(
        *answer.borrow(),
        Some(Err(
            "the window closed before the drawing presented".to_string()
        ))
    );
}
