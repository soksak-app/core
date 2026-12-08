use super::*;

use ::windows::Win32::Foundation::RECT;
use ::windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};
use std::cell::Cell;
use std::rc::Rc;
use webview2_com::ExecuteScriptCompletedHandler;

use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;
use crate::platform::windows::window::set_cloaked;
use crate::platform::windows::window::tests::{TestWindow, hold_desktop, load_page};
use soksak_host_test_support::platform::messages::run_messages_until;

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
    assert_eq!(drawn_ticket(r#"{"surfaceDrawn":7}"#), Some(7));
    assert_eq!(drawn_ticket(r#"{"surfaceDrawn":0}"#), Some(0));
    assert_eq!(drawn_ticket(r#""surfaceDrawn""#), None);
    assert_eq!(drawn_ticket(r#"{"call":"Workspace"}"#), None);
    assert_eq!(drawn_ticket(r#"{"surfaceDrawn":"seven"}"#), None);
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
    run_messages_until(|| view.notices.drawn.borrow().contains(&2));
    assert_eq!(answered.get(), 0);
    post_notice(&main, 3);
    run_messages_until(|| answered.get() == 1);
    // A notice that arrives before its wait ends the wait at the next presentation.
    post_notice(&main, 4);
    run_messages_until(|| view.notices.drawn.borrow().contains(&4));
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
    run_messages_until(|| early.get());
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
