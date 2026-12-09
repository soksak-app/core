use super::*;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::RECT;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    QS_ALLINPUT, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage,
};

use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;
use crate::platform::windows::window::set_cloaked;
use crate::platform::windows::window::tests::{TestWindow, hold_desktop, load_page};

/// The longest time that a test waits for a presentation; a wait that ends later is a failure of the test.
const WAIT: Duration = Duration::from_secs(10);

/// Runs the messages of the test thread until ended holds or the test waited WAIT, and tells whether ended holds.
fn run_until(ended: &Cell<bool>) -> bool {
    run_messages_until(|| ended.get())
}

/// Runs the messages of the test thread until ended answers true or the test waited WAIT, and tells whether ended answers true.
fn run_messages_until(ended: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while !ended() && start.elapsed() < WAIT {
        // The wait returns at the next message of the thread or after the rest of the time, so the loop takes no turn without one.
        let rest = WAIT.saturating_sub(start.elapsed()).as_millis() as u32;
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
    let _desktop = hold_desktop();
    let (_window, main) = shown_main_page();
    let presented = Rc::new(Cell::new(false));
    let noting = presented.clone();
    after_presentation(&platform_view(&main), Box::new(move || noting.set(true)))
        .expect("the wait did not start");
    assert!(run_until(&presented), "the page presented no frame");
}

// contract: platform.windows.presentation.waits-need-a-main-web-view
#[test]
fn the_presentation_waits_need_a_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let view = TestWebview::new(&window);
    assert!(after_presentation(&platform_view(&view), Box::new(|| {})).is_err());
    assert!(after_drawn(window.handle(), 1, Box::new(|_| {})).is_err());
    assert!(main_presentation(&platform_view(&view)).is_err());
}

// contract: platform.windows.presentation.settled-wait-takes-the-presentation
#[test]
fn the_settled_wait_takes_the_main_presentation() {
    let _desktop = hold_desktop();
    let (window, main) = shown_main_page();
    let present = main_presentation(&platform_view(&main)).expect("no presentation");
    assert!(holds_presentation(present));
    let settled = Rc::new(std::cell::RefCell::new(None));
    let noting = settled.clone();
    after_settled(
        window.handle(),
        present,
        Box::new(move |result| *noting.borrow_mut() = Some(result)),
    )
    .expect("the settled wait did not start");
    assert!(
        run_messages_until(|| settled.borrow().is_some()),
        "the settled wait did not end"
    );
    let time = settled
        .borrow_mut()
        .take()
        .unwrap()
        .expect("the settled wait failed");
    assert!(
        time.is_finite() && time > 0.0,
        "the settled time {time} is no time"
    );
    assert!(!holds_presentation(present));
}

/// The settled answer of a test: None until the wait ended.
type Settled = Rc<std::cell::RefCell<Option<Result<f64, String>>>>;

/// Starts the settled wait of window with a presentation of a function that answers answer, and returns whether the function ran
/// and the answer of the wait.
fn settle_function(window: Handle, answer: Result<(), String>) -> (Rc<Cell<bool>>, Settled) {
    let called = Rc::new(Cell::new(false));
    let calling = called.clone();
    let answer = std::cell::RefCell::new(Some(answer));
    let present = function_presentation(Box::new(move |presented| {
        calling.set(true);
        presented(
            answer
                .borrow_mut()
                .take()
                .expect("the presentation ran twice"),
        );
        Ok(())
    }))
    .expect("no function presentation");
    assert!(holds_presentation(present));
    let settled = Settled::default();
    let noting = settled.clone();
    after_settled(
        window,
        present,
        Box::new(move |result| *noting.borrow_mut() = Some(result)),
    )
    .expect("the settled wait did not start");
    (called, settled)
}

// contract: platform.windows.presentation.settled-wait-ends-after-the-composition
#[test]
fn the_settled_wait_of_a_function_ends_after_the_composition_that_follows_its_answer() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let before = super::super::events::monotonic_ns().expect("no clock") as f64 / 1e6;
    let (called, settled) = settle_function(window.handle(), Ok(()));
    assert!(
        run_messages_until(|| settled.borrow().is_some()),
        "the settled wait did not end"
    );
    assert!(
        called.get(),
        "the settled wait did not call the presentation"
    );
    let time = settled
        .borrow_mut()
        .take()
        .unwrap()
        .expect("the settled wait failed");
    assert!(
        time.is_finite() && time >= before,
        "the settled time {time} is not after the call at {before}"
    );

    let (_, failed) = settle_function(window.handle(), Err("the frame was not drawn".into()));
    assert!(
        run_messages_until(|| failed.borrow().is_some()),
        "the failed settled wait did not end"
    );
    let failure = failed
        .borrow_mut()
        .take()
        .unwrap()
        .expect_err("a failed presentation settled");
    assert!(failure.contains("the frame was not drawn"), "{failure}");
}

// contract: platform.windows.presentation.settled-wait-follows-the-open-transaction
#[test]
fn a_settled_wait_waits_for_the_open_transaction_of_its_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let (_answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    let (called, settled) = settle_function(window.handle(), Ok(()));
    // Two refreshes after the answer of the presentation: a wait that did not follow the transaction would have ended by then.
    for _ in 0..2 {
        let refreshed = Rc::new(Cell::new(false));
        let noting = refreshed.clone();
        after_refresh(window.handle(), Box::new(move |_| noting.set(true)))
            .expect("no refresh wait");
        assert!(run_until(&refreshed), "the refresh wait did not end");
    }
    assert!(
        called.get(),
        "the settled wait did not call the presentation"
    );
    assert!(
        settled.borrow().is_none(),
        "the settled wait ended inside the open transaction"
    );
    assert!(
        commit_layout(window.handle(), 1),
        "the transaction was not committed"
    );
    assert!(
        run_messages_until(|| settled.borrow().is_some()),
        "the settled wait did not end after the commit"
    );
    assert!(settled.borrow_mut().take().unwrap().is_ok());
}

// contract: platform.windows.presentation.injected-failure-fails-one-settled-wait
#[test]
fn an_injected_failure_fails_the_next_settled_wait_once() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    inject_settled_failure();
    let (_, failed) = settle_function(window.handle(), Ok(()));
    assert!(
        run_messages_until(|| failed.borrow().is_some()),
        "the injected settled wait did not end"
    );
    assert!(
        failed.borrow_mut().take().unwrap().is_err(),
        "the injected failure did not fail the wait"
    );
    let (_, settled) = settle_function(window.handle(), Ok(()));
    assert!(
        run_messages_until(|| settled.borrow().is_some()),
        "the next settled wait did not end"
    );
    assert!(
        settled.borrow_mut().take().unwrap().is_ok(),
        "the injection failed a second wait"
    );
}

// contract: platform.windows.presentation.refresh-wait-ends-at-the-next-composition
#[test]
fn the_refresh_wait_ends_on_the_ui_thread_after_the_call() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let before = super::super::events::monotonic_ns().expect("no clock") as f64 / 1e6;
    let refreshed = Rc::new(std::cell::RefCell::new(None));
    let noting = refreshed.clone();
    after_refresh(
        window.handle(),
        Box::new(move |result| *noting.borrow_mut() = Some(result)),
    )
    .expect("no refresh wait");
    assert!(
        run_messages_until(|| refreshed.borrow().is_some()),
        "the refresh wait did not end"
    );
    let time = refreshed
        .borrow_mut()
        .take()
        .unwrap()
        .expect("the refresh wait failed");
    assert!(
        time.is_finite() && time >= before,
        "the refresh time {time} is not after the call at {before}"
    );
    let destroyed = TestWindow::new();
    let handle = destroyed.handle();
    drop(destroyed);
    assert!(
        after_refresh(handle, Box::new(|_| {})).is_err(),
        "a destroyed window took a refresh wait"
    );
}

/// The answers of the preparations of a test, each with its ticket, in their order.
type Answers = Rc<std::cell::RefCell<Vec<(u64, bool)>>>;

/// The answer of the preparation of one ticket: whether the preparation allowed it.
type Answer = Box<dyn Fn(bool)>;

/// The answers of the preparations and the function that makes the answer of a ticket.
fn answers() -> (Answers, impl Fn(u64) -> Answer) {
    let answers = Answers::default();
    let answering = answers.clone();
    (answers, move |ticket: u64| -> Answer {
        let answers = answering.clone();
        Box::new(move |allowed| answers.borrow_mut().push((ticket, allowed)))
    })
}

/// Watches the ends of the transactions of the test thread and returns the windows of the ends, in their order.
fn watched_ends() -> Arc<Mutex<Vec<Handle>>> {
    let ends = Arc::new(Mutex::new(Vec::new()));
    let ending = ends.clone();
    watch_layout_ends(Box::new(move |window| {
        ending.lock().expect("the ends were poisoned").push(window)
    }))
    .expect("the ends were not watched");
    ends
}

fn ended(ends: &Arc<Mutex<Vec<Handle>>>) -> Vec<Handle> {
    ends.lock().expect("the ends were poisoned").clone()
}

// contract: platform.windows.layout.begin-opens-and-commit-ends
#[test]
fn a_preparation_opens_the_transaction_and_its_commit_ends_it() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let ends = watched_ends();
    let (answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    assert_eq!(*answers.borrow(), [(1, true)]);
    assert!(
        !commit_layout(window.handle(), 2),
        "another ticket committed the transaction"
    );
    assert!(ended(&ends).is_empty());
    assert!(
        commit_layout(window.handle(), 1),
        "the open preparation did not commit"
    );
    assert_eq!(ended(&ends), [window.handle()]);
    assert!(
        !commit_layout(window.handle(), 1),
        "an ended transaction committed again"
    );
}

// contract: platform.windows.layout.preparation-extends-the-open-transaction
#[test]
fn a_later_preparation_extends_the_open_transaction() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let ends = watched_ends();
    let (answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    assert_eq!(*answers.borrow(), [(1, true), (2, true)]);
    assert!(
        !commit_layout(window.handle(), 1),
        "a preparation that was taken over committed"
    );
    assert!(
        commit_layout(window.handle(), 2),
        "the open preparation did not commit"
    );
    assert_eq!(ended(&ends), [window.handle()]);
}

// contract: platform.windows.layout.drawn-preparation-waits-for-the-end
#[test]
fn a_preparation_after_the_drawing_notice_waits_for_the_end_of_the_transaction() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let ends = watched_ends();
    let (answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    drawn_noticed(window.handle(), 1);
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    assert_eq!(
        *answers.borrow(),
        [(1, true)],
        "a preparation took over a drawn transaction"
    );
    assert!(
        commit_layout(window.handle(), 1),
        "the drawn preparation did not commit"
    );
    assert_eq!(ended(&ends), [window.handle()]);
    // The waiting preparation starts in the next turn, and a preparation of that turn starts behind it.
    begin_layout(window.handle(), 3, answer(3)).expect("the preparation did not begin");
    assert_eq!(
        *answers.borrow(),
        [(1, true)],
        "a waiting preparation started in the turn of the end"
    );
    assert!(run_messages_until(|| answers.borrow().len() == 3));
    assert_eq!(*answers.borrow(), [(1, true), (2, true), (3, true)]);
    assert!(
        commit_layout(window.handle(), 3),
        "the open preparation did not commit"
    );
}

// contract: platform.windows.layout.cancel-refuses-and-ends
#[test]
fn the_cancel_of_a_window_refuses_its_waiting_preparations_and_ends_its_transaction() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let ends = watched_ends();
    let (answers, answer) = answers();
    cancel_layout(window.handle());
    assert!(
        ended(&ends).is_empty(),
        "a window without a transaction ended one"
    );
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    drawn_noticed(window.handle(), 1);
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    cancel_layout(window.handle());
    assert_eq!(*answers.borrow(), [(1, true), (2, false)]);
    assert_eq!(ended(&ends), [window.handle()]);
    assert!(
        !commit_layout(window.handle(), 1),
        "a cancelled preparation committed"
    );
}

// contract: platform.windows.layout.cancel-of-a-ticket-names-one-preparation
#[test]
fn the_cancel_of_a_ticket_refuses_or_ends_only_that_ticket() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let ends = watched_ends();
    let (answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    drawn_noticed(window.handle(), 1);
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    begin_layout(window.handle(), 3, answer(3)).expect("the preparation did not begin");
    cancel_layout_ticket(window.handle(), 2);
    assert_eq!(*answers.borrow(), [(1, true), (2, false)]);
    assert!(
        ended(&ends).is_empty(),
        "the cancel of a waiting ticket ended the transaction"
    );
    cancel_layout_ticket(window.handle(), 1);
    assert_eq!(ended(&ends), [window.handle()]);
    assert!(run_messages_until(|| answers.borrow().len() == 3));
    assert_eq!(answers.borrow()[2], (3, true));
    assert!(
        commit_layout(window.handle(), 3),
        "the open preparation did not commit"
    );
}

// contract: platform.windows.layout.destruction-cancels-the-transaction
#[test]
fn the_destruction_of_the_window_cancels_its_transaction() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let ends = watched_ends();
    let (answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    drawn_noticed(window.handle(), 1);
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    assert_eq!(*answers.borrow(), [(1, true), (2, false)]);
    assert_eq!(ended(&ends), [window.handle()]);
}

// contract: platform.windows.layout.begin-needs-a-window
#[test]
fn a_preparation_of_no_window_is_refused() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    let (answers, answer) = answers();
    assert!(begin_layout(window.handle(), 1, answer(1)).is_err());
    assert!(
        answers.borrow().is_empty(),
        "a refused preparation was answered"
    );
}

// contract: platform.windows.layout.join-needs-the-open-ticket
#[test]
fn a_view_joins_no_transaction_on_windows() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let (_answers, answer) = answers();
    let join = |ticket: u64| {
        join_view(
            window.handle(),
            ticket,
            0x7005,
            Box::new(|| {}),
            Box::new(|_: &str| {}),
        )
    };
    assert!(matches!(join(1), Ok(None)), "a view joined no transaction");
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    assert!(matches!(join(2), Ok(None)), "a view joined another ticket");
    match join(1) {
        Err(failure) => assert_eq!(
            failure,
            "view presentation wait is not implemented on windows"
        ),
        Ok(_) => panic!("a view joined the open transaction without a document view"),
    }
}

// contract: platform.windows.layout.ends-are-watched-once
#[test]
fn the_ends_of_the_transactions_are_watched_once() {
    let _ends = watched_ends();
    assert!(watch_layout_ends(Box::new(|_| {})).is_err());
}

// contract: platform.windows.layout.settle-state-lists-the-open-transactions
#[cfg(feature = "diagnostics")]
#[test]
fn the_settle_state_lists_the_open_transactions() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let (_answers, answer) = answers();
    begin_layout(window.handle(), 4, answer(4)).expect("the preparation did not begin");
    drawn_noticed(window.handle(), 4);
    begin_layout(window.handle(), 5, answer(5)).expect("the preparation did not begin");
    let state: serde_json::Value =
        serde_json::from_str(&settle_state()).expect("the settle state is no JSON");
    assert_eq!(
        state,
        serde_json::json!({
            "holdOpen": false,
            "layouts": [{"window": window.handle(), "ticket": 4, "committing": false, "joins": 0, "unresolved": 0, "waiting": 1}],
            "waits": [],
        })
    );
    cancel_layout(window.handle());
    let state: serde_json::Value =
        serde_json::from_str(&settle_state()).expect("the settle state is no JSON");
    assert_eq!(state["layouts"], serde_json::json!([]));
}

// contract: platform.windows.layout.trace-records-begin-and-commit
#[cfg(feature = "diagnostics")]
#[test]
fn the_trace_records_the_begin_and_the_end_of_each_transaction() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let (_answers, answer) = answers();
    layout_trace_start();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    assert!(commit_layout(window.handle(), 1));
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    cancel_layout(window.handle());
    let records = layout_trace_stop();
    assert_eq!(records.len(), 2);
    let (present, cancel) = (&records[0], &records[1]);
    assert_eq!((present.ticket, present.commit_path), (1, Some("present")));
    assert_eq!((cancel.ticket, cancel.commit_path), (2, Some("cancel")));
    for record in &records {
        assert!(record.begun <= record.committed, "{record:?}");
        assert_eq!(record.open_at_commit, 0.0);
        assert!(record.flushed.is_nan() && record.displayed.is_nan() && record.refreshed.is_nan());
    }
    assert!(
        layout_trace_stop().is_empty(),
        "a stopped trace kept its records"
    );
}

// contract: platform.windows.layout.observer-sees-each-start-and-end
#[test]
fn the_layout_observer_sees_each_start_and_end() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let reports = Arc::new(Mutex::new(Vec::new()));
    let report = |what: &'static str| {
        let reports = Arc::clone(&reports);
        Box::new(move |window: Handle| {
            reports
                .lock()
                .expect("the reports were poisoned")
                .push((what, window))
        })
    };
    observe_layout(report("started"), report("ended"));
    let (_answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    assert!(
        commit_layout(window.handle(), 2),
        "the open preparation did not commit"
    );
    assert_eq!(
        *reports.lock().expect("the reports were poisoned"),
        [
            ("started", window.handle()),
            ("started", window.handle()),
            ("ended", window.handle())
        ]
    );
}
