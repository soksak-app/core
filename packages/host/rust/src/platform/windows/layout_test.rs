use super::*;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};

use ::windows::Win32::Foundation::RECT;
use ::windows::Win32::System::Threading::INFINITE;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    QS_ALLINPUT, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage,
};

use crate::platform::windows::activity_observers::tests::{on_ui, start_test_ui_thread};
use crate::platform::windows::events::monotonic_ns;
use crate::platform::windows::ui_thread::on_ui_thread;
use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;
use crate::platform::windows::window::set_cloaked;
use crate::platform::windows::window::tests::{
    TestWindow, hold_desktop, load_page, show_transparent,
};

/// Runs the messages of the test thread until ended answers true. Each step of a presentation, a preparation or a settled wait comes
/// as a message of the thread, so the loop waits for the next message without a bound of its own; the runner limits the test.
fn run_messages_until(ended: impl Fn() -> bool) {
    while !ended() {
        // The wait returns at the next message of the thread.
        unsafe { MsgWaitForMultipleObjects(None, false, INFINITE, QS_ALLINPUT) };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _translated = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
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
    run_messages_until(|| presented.get());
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
    let answer = SettledAnswer::default();
    let answering = answer.clone();
    after_settled(
        window.handle(),
        present,
        Box::new(move |result| *answering.borrow_mut() = Some(result)),
    )
    .expect("the settled wait did not start");
    assert!(!holds_presentation(present));
    run_messages_until(|| answer.borrow().is_some());
    assert!(
        matches!(*answer.borrow(), Some(Ok(_))),
        "the settled wait of the main page answered {:?}",
        answer.borrow()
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
    run_messages_until(|| answers.borrow().len() == 3);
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
    run_messages_until(|| answers.borrow().len() == 3);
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

// contract: platform.windows.layout.settle-state-lists-the-open-transactions, platform.windows.presentation.settle-state-lists-the-settled-waits
#[cfg(feature = "diagnostics")]
#[test]
fn the_settle_state_lists_the_open_transactions() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let (_answers, answer) = answers();
    begin_layout(window.handle(), 4, answer(4)).expect("the preparation did not begin");
    drawn_noticed(window.handle(), 4);
    begin_layout(window.handle(), 5, answer(5)).expect("the preparation did not begin");
    let (settled, _) = settled(window.handle(), Ok(()));
    let state: serde_json::Value =
        serde_json::from_str(&settle_state()).expect("the settle state is no JSON");
    let ms = state["waits"][0]["ms"]
        .as_f64()
        .expect("the settled wait names no time since its request");
    assert!(
        ms >= 0.0,
        "the settled wait reports {ms} ms since its request"
    );
    assert_eq!(
        state,
        serde_json::json!({
            "holdOpen": false,
            "layouts": [{"window": window.handle(), "ticket": 4, "committing": false, "joins": 0, "unresolved": 0, "waiting": 1}],
            "waits": [{"window": window.handle(), "stage": "transaction", "ms": ms}],
        })
    );
    cancel_layout(window.handle());
    let state: serde_json::Value =
        serde_json::from_str(&settle_state()).expect("the settle state is no JSON");
    assert_eq!(state["layouts"], serde_json::json!([]));
    assert_eq!(state["waits"], serde_json::json!([]));
    assert!(
        matches!(*settled.borrow(), Some(Ok(_))),
        "the settled wait answered {:?} after the cancel, want its answer",
        settled.borrow()
    );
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

/// Starts the refresh wait of window on the UI thread of the test and returns the receiver of its answer: the result, the time of
/// the clock of the capture at the answer, and whether the answer ran on the UI thread.
fn after_refresh(window: Handle) -> mpsc::Receiver<(Result<f64, String>, f64, bool)> {
    use super::super::super::Platform;
    use super::super::Windows;
    let (sender, answers) = mpsc::channel();
    on_ui(move || {
        Windows.after_refresh(
            window,
            Box::new(move |result| {
                let answered = capture_clock();
                sender
                    .send((result, answered, on_ui_thread()))
                    .expect("the test waits for the answer");
            }),
        )
    })
    .expect("the refresh wait was refused");
    answers
}

/// The time (ms) of the clock of the capture.
fn capture_clock() -> f64 {
    monotonic_ns().expect("the clock of the capture was not read") as f64 / 1e6
}

// contract: platform.windows.presentation.refresh-wait-answers-the-next-refresh
#[test]
fn the_refresh_wait_answers_at_the_next_refresh_of_the_display_of_the_window() {
    use super::super::super::Platform;
    use super::super::Windows;
    let _desktop = hold_desktop();
    start_test_ui_thread();
    let window = TestWindow::new();
    show_transparent(&window);
    let rate = Windows
        .window_refresh_rate(window.handle())
        .expect("the refresh rate was not read")
        .expect("the window has no refresh rate");
    let called = capture_clock();
    let (result, answered, on_ui) = after_refresh(window.handle())
        .recv()
        .expect("the refresh wait answers");
    let target = result.expect("the refresh wait failed");
    assert!(on_ui, "the refresh wait answered outside the UI thread");
    let period = 1000.0 / rate as f64;
    assert!(
        target > called && target <= answered + period,
        "the target time {target}, want later than the call at {called} and at most the period {period} ms later than the answer at {answered}"
    );
}

// contract: platform.windows.presentation.refresh-wait-answers-the-next-refresh
#[test]
fn the_refresh_wait_of_a_window_on_no_screen_answers_its_error() {
    let _desktop = hold_desktop();
    start_test_ui_thread();
    let window = TestWindow::new();
    let hidden = window.handle();
    let (result, _, on_ui) = after_refresh(hidden)
        .recv()
        .expect("the refresh wait answers");
    assert_eq!(result, Err("the window is on no screen".to_string()));
    assert!(
        on_ui,
        "the refresh wait of a hidden window answered outside the UI thread"
    );
    drop(window);
    let (result, _, on_ui) = after_refresh(hidden)
        .recv()
        .expect("the refresh wait answers");
    assert_eq!(result, Err("the window is on no screen".to_string()));
    assert!(
        on_ui,
        "the refresh wait of a destroyed window answered outside the UI thread"
    );
}

/// The answer of a settled wait of a test, None before it answered.
type SettledAnswer = Rc<std::cell::RefCell<Option<Result<f64, String>>>>;

/// Starts a settled wait of window with a function presentation that counts its calls and answers with presented, and checks that the
/// wait took the presentation.
fn settled(window: Handle, presented: Result<(), String>) -> (SettledAnswer, Rc<Cell<u32>>) {
    let calls = Rc::new(Cell::new(0));
    let counting = calls.clone();
    let present = function_presentation(Box::new(move |done| {
        counting.set(counting.get() + 1);
        done(presented.clone());
        Ok(())
    }))
    .expect("no function presentation");
    let answer = SettledAnswer::default();
    let answering = answer.clone();
    after_settled(
        window,
        present,
        Box::new(move |result| *answering.borrow_mut() = Some(result)),
    )
    .expect("the settled wait did not start");
    assert!(
        !holds_presentation(present),
        "the settled wait did not take the presentation"
    );
    (answer, calls)
}

// contract: platform.windows.presentation.settled-wait-takes-the-presentation
#[test]
fn the_settled_wait_of_a_window_without_a_transaction_answers_after_the_presentation() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let before = layout_clock();
    let (answer, calls) = settled(window.handle(), Ok(()));
    let displayed = answer
        .borrow()
        .clone()
        .expect("the settled wait did not answer")
        .expect("the settled wait failed");
    assert_eq!(
        calls.get(),
        1,
        "the settled wait asked the presentation more than once"
    );
    assert!(
        displayed >= before && displayed <= layout_clock(),
        "the settled wait answered the time {displayed}, want the time of the end of the presentation"
    );
}

// contract: platform.windows.presentation.settled-wait-waits-for-the-transactions
#[test]
fn the_settled_wait_waits_for_the_transactions_of_its_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let (answers, answer) = answers();
    begin_layout(window.handle(), 1, answer(1)).expect("the preparation did not begin");
    drawn_noticed(window.handle(), 1);
    begin_layout(window.handle(), 2, answer(2)).expect("the preparation did not begin");
    let (settled, calls) = settled(window.handle(), Ok(()));
    assert!(
        settled.borrow().is_none() && calls.get() == 0,
        "the settled wait answered {:?} after {} presentations while the window had a transaction",
        settled.borrow(),
        calls.get()
    );
    assert_eq!(settled_stages(), [(window.handle(), "transaction")]);
    assert!(
        commit_layout(window.handle(), 1),
        "the open preparation did not commit"
    );
    // The waiting preparation starts in the next turn, so the window still has a transaction.
    assert!(
        settled.borrow().is_none() && calls.get() == 0,
        "the settled wait answered while a preparation waited for the next turn"
    );
    run_messages_until(|| answers.borrow().len() == 2);
    assert!(
        settled.borrow().is_none(),
        "the settled wait answered while the started preparation was open"
    );
    assert!(
        commit_layout(window.handle(), 2),
        "the started preparation did not commit"
    );
    assert!(
        matches!(*settled.borrow(), Some(Ok(_))) && calls.get() == 1 && settled_stages().is_empty(),
        "the settled wait answered {:?} after {} presentations with the waits {:?}, want its answer once the window settled",
        settled.borrow(),
        calls.get(),
        settled_stages()
    );
}

// contract: platform.windows.presentation.settled-wait-ends-with-its-failure
#[test]
fn the_settled_wait_ends_with_the_failure_of_its_presentation_or_of_the_injection() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let failure = "the content did not present".to_string();
    let (answer, _) = settled(window.handle(), Err(failure.clone()));
    assert_eq!(
        *answer.borrow(),
        Some(Err(failure)),
        "the settled wait did not answer the failure of the presentation"
    );
    inject_settled_failure();
    let (answer, calls) = settled(window.handle(), Ok(()));
    assert_eq!(
        (answer.borrow().clone(), calls.get()),
        (
            Some(Err("injected native presentation failure".to_string())),
            0
        ),
        "the settled wait after the injection did not answer the injected failure"
    );
    let (answer, _) = settled(window.handle(), Ok(()));
    assert!(
        matches!(*answer.borrow(), Some(Ok(_))),
        "the settled wait after the injected one answered {:?}, want its answer",
        answer.borrow()
    );
    let refused = SettledAnswer::default();
    let refusing = refused.clone();
    after_settled(
        window.handle(),
        &raw const refused as Handle,
        Box::new(move |result| *refusing.borrow_mut() = Some(result)),
    )
    .expect("the settled wait did not start");
    assert_eq!(
        *refused.borrow(),
        Some(Err("the settled wait has no presentation".to_string()))
    );
}
