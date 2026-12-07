use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use ::windows::Win32::Foundation::{LPARAM, WPARAM};
use ::windows::Win32::System::Shutdown::ShutdownBlockReasonQuery;
use ::windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GA_PARENT, GetAncestor, GetDesktopWindow, SendMessageW, WM_QUERYENDSESSION,
};
use ::windows::core::{PCWSTR, PWSTR, w};

use super::*;

/// A state whose holds and exits are recorded in calls.
fn recorded() -> (QuitRequestState, Rc<RefCell<Vec<String>>>) {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let (block, unblock, exit) = (calls.clone(), calls.clone(), calls.clone());
    let state = QuitRequestState::new(
        Box::new(move || {
            block.borrow_mut().push("block".into());
            Ok(())
        }),
        Box::new(move || {
            unblock.borrow_mut().push("unblock".into());
            Ok(())
        }),
        Box::new(move |code| exit.borrow_mut().push(format!("exit {code}"))),
    );
    (state, calls)
}

/// Runs a query and records the quit that it starts.
fn query(state: &mut QuitRequestState, calls: &Rc<RefCell<Vec<String>>>) -> bool {
    let (may_end, quit) = state.query();
    if quit {
        calls.borrow_mut().push("quit".into());
    }
    may_end
}

// contract: platform.windows.quit-request.query-holds-the-session-until-the-answer
#[test]
fn the_query_of_the_session_end_holds_it_until_the_answer() {
    let (mut state, calls) = recorded();
    assert!(!query(&mut state, &calls));
    assert!(!query(&mut state, &calls));
    state.answer();
    assert!(query(&mut state, &calls));
    state.end(true);
    assert_eq!(*calls.borrow(), ["block", "quit", "unblock", "exit 0"]);
}

// contract: platform.windows.quit-request.cancel-releases-the-session
#[test]
fn the_cancel_of_the_quit_releases_the_session() {
    let (mut state, calls) = recorded();
    state.cancel();
    query(&mut state, &calls);
    state.end(false);
    state.cancel();
    state.cancel();
    query(&mut state, &calls);
    assert_eq!(
        *calls.borrow(),
        ["block", "quit", "unblock", "block", "quit"]
    );
}

// contract: platform.windows.quit-request.session-end-ends-the-process
#[test]
fn the_end_of_the_session_before_the_answer_ends_the_process_with_a_failure() {
    let (mut state, calls) = recorded();
    state.block = Box::new(|| Err("refused".into()));
    query(&mut state, &calls);
    state.end(true);
    assert_eq!(*calls.borrow(), ["quit", "exit 1"]);
}

// contract: platform.windows.quit-request.query-holds-the-session-until-the-answer
#[test]
fn the_quit_request_window_receives_the_query_of_the_session_end() {
    let (quits, quit) = mpsc::channel();
    on_quit_request(Box::new(move |pid, sender| {
        quits.send((pid, sender)).expect("the receiver of the quit");
    }))
    .expect("the quit request window");
    // FindWindowW finds only top-level windows, which receive the broadcast of the session end.
    let window = unsafe { FindWindowW(w!("soksak-quit-request"), PCWSTR::null()) }
        .expect("a top-level window of the class");
    assert_eq!(unsafe { GetAncestor(window, GA_PARENT) }, unsafe {
        GetDesktopWindow()
    });
    // The window belongs to this thread, so SendMessageW calls its procedure at once.
    let answer =
        unsafe { SendMessageW(window, WM_QUERYENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
    assert_eq!(answer.0, 0);
    assert_eq!(quit.try_recv(), Ok((0, String::new())));
    let mut reason = [0u16; 256];
    let mut length = reason.len() as u32;
    unsafe { ShutdownBlockReasonQuery(window, Some(PWSTR(reason.as_mut_ptr())), &mut length) }
        .expect("a reason that holds the session end");
    answer_quit_requests();
    let mut length = reason.len() as u32;
    assert!(
        unsafe { ShutdownBlockReasonQuery(window, Some(PWSTR(reason.as_mut_ptr())), &mut length) }
            .is_err(),
        "the reason holds the session end after the answer"
    );
    let answer =
        unsafe { SendMessageW(window, WM_QUERYENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
    assert_eq!(answer.0, 1);
    assert_eq!(
        on_quit_request(Box::new(|_, _| {})),
        Err("the quit request handler is already registered".to_string())
    );
}

/// The quit of the process takes the next termination event of the system, and the handler calls it on a thread named
/// termination with the signal of the event and no sender.
fn quit_of_test() -> (Quit, mpsc::Receiver<(i32, i32, Option<String>)>) {
    let (sender, received) = mpsc::channel();
    let quit: Quit = Box::new(move |signal, sender_pid| {
        let thread = std::thread::current().name().map(str::to_string);
        sender
            .send((signal, sender_pid, thread))
            .expect("the test waits for the quit");
    });
    (quit, received)
}

// The system calls the handler of on_termination with each console control event on a thread of its own; the test calls it with
// the events that the system sends. The first termination event runs the quit with SIGINT for a Ctrl+C or a Ctrl+Break and with
// SIGTERM for a close, a logoff or a shutdown, and an event after it passes on to the default handler. The handler and its quit
// belong to the process, so the cases run in one test, in order.
// contract: platform.windows.termination.first-console-event-requests-the-quit
#[test]
fn the_first_console_event_requests_the_quit_and_the_next_pass_on() {
    for (event, signal) in [
        (CTRL_C_EVENT, SIGINT),
        (CTRL_BREAK_EVENT, SIGINT),
        (CTRL_CLOSE_EVENT, SIGTERM),
        (CTRL_LOGOFF_EVENT, SIGTERM),
        (CTRL_SHUTDOWN_EVENT, SIGTERM),
    ] {
        let (quit, received) = quit_of_test();
        on_termination(quit).unwrap();
        // SAFETY: the handler takes the number of a console control event, as the system calls it.
        assert!(
            unsafe { handler(event) }.as_bool(),
            "the first event {event} is handled"
        );
        assert_eq!(
            received.recv_timeout(Duration::from_secs(10)),
            Ok((signal, 0, Some("termination".to_string()))),
            "the quit of the event {event}"
        );
        // SAFETY: as above.
        assert!(
            !unsafe { handler(event) }.as_bool(),
            "the event {event} after the first passes on to the default handler"
        );
    }
    // An event that is no termination event passes on and leaves the quit for the next termination event.
    let (quit, received) = quit_of_test();
    on_termination(quit).unwrap();
    // SAFETY: as above; 3 is the number of no console control event.
    assert!(!unsafe { handler(3) }.as_bool());
    // SAFETY: as above.
    assert!(unsafe { handler(CTRL_C_EVENT) }.as_bool());
    assert_eq!(
        received.recv_timeout(Duration::from_secs(10)),
        Ok((SIGINT, 0, Some("termination".to_string())))
    );
}
