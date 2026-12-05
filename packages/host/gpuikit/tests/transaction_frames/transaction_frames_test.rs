//! The window states of the transaction frames (docs/spec/hosts.md#gpuikit-decisions, K3), driven by frames that record each
//! call: a request belongs to one open transaction, only a presented transaction frame holds its window, and the held windows
//! are released when no transaction of the process is open.

use std::cell::RefCell;
use std::rc::Rc;

use super::{FrameOutcome, State, Transactions, WindowFrames};

/// A call that the adapter made to the frames of a window.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Call {
    Request(u64),
    Cancel(u64),
    Hold,
    Release,
}

/// Frames that record the calls of the adapter.
struct Recorded(Rc<RefCell<Vec<Call>>>);

impl WindowFrames for Recorded {
    fn request(&mut self, request: u64) {
        self.0.borrow_mut().push(Call::Request(request));
    }
    fn cancel(&mut self, request: u64) {
        self.0.borrow_mut().push(Call::Cancel(request));
    }
    fn hold(&mut self) {
        self.0.borrow_mut().push(Call::Hold);
    }
    fn release(&mut self) {
        self.0.borrow_mut().push(Call::Release);
    }
}

/// Attaches window to transactions with recorded frames and returns their calls.
fn attached(transactions: &mut Transactions, window: usize) -> Rc<RefCell<Vec<Call>>> {
    let calls = Rc::new(RefCell::new(Vec::new()));
    transactions.attach(window, Box::new(Recorded(Rc::clone(&calls))));
    calls
}

/// The request that window waits for.
fn waiting(transactions: &Transactions, window: usize) -> u64 {
    match transactions.state(window) {
        Some(State::Framed(request)) => request,
        state => panic!("window {window} waits for no transaction frame: {state:?}"),
    }
}

// The end of a transaction cancels the request that waits, and the frame of that request, which presented after the end, starts no
// hold that no end would release.
// contract: gpuikit.transaction-frames.frame-after-the-end-holds-nothing
#[test]
fn a_frame_that_presents_after_the_end_of_its_transaction_holds_nothing() {
    let mut transactions = Transactions::default();
    let calls = attached(&mut transactions, 1);
    transactions.started(1);
    let request = waiting(&transactions, 1);
    transactions.ended(1);
    assert_eq!(transactions.state(1), Some(State::Idle));
    transactions.outcome(1, request, FrameOutcome::Presented);
    assert_eq!(
        transactions.state(1),
        Some(State::Idle),
        "a frame after the end held the window"
    );
    assert_eq!(
        *calls.borrow(),
        [Call::Request(request), Call::Cancel(request)],
        "the end cancels the request, and the late frame holds nothing"
    );
}

// A transaction frame that did not present starts no hold, and the window asks again while its transaction stays open.
// contract: gpuikit.transaction-frames.failed-frame-holds-nothing
#[test]
fn a_failed_frame_holds_nothing_and_the_window_asks_again() {
    let mut transactions = Transactions::default();
    let calls = attached(&mut transactions, 1);
    transactions.started(1);
    let failed = waiting(&transactions, 1);
    transactions.outcome(
        1,
        failed,
        FrameOutcome::NotPresented("no drawable".to_string()),
    );
    let again = waiting(&transactions, 1);
    assert_ne!(again, failed, "the window asks with a request of its own");
    transactions.outcome(1, again, FrameOutcome::Presented);
    assert_eq!(transactions.state(1), Some(State::Held));
    transactions.ended(1);
    assert_eq!(transactions.state(1), Some(State::Idle));
    assert_eq!(
        *calls.borrow(),
        [
            Call::Request(failed),
            Call::Request(again),
            Call::Hold,
            Call::Release
        ],
        "only the presented frame holds the window, and the end releases it"
    );
}

// The Core Animation hold is shared by the process, so a held window stays held at the end of its own transaction while another
// window has one open, and both are released, once each, when the last transaction ends.
// contract: gpuikit.transaction-frames.held-windows-are-released-when-no-transaction-is-open
#[test]
fn two_windows_are_released_when_no_transaction_of_the_process_is_open() {
    let mut transactions = Transactions::default();
    let first = attached(&mut transactions, 1);
    let second = attached(&mut transactions, 2);
    transactions.started(1);
    transactions.started(2);
    transactions.outcome(1, waiting(&transactions, 1), FrameOutcome::Presented);
    transactions.ended(1);
    assert_eq!(
        transactions.state(1),
        Some(State::Held),
        "the end of one transaction released a window while another is open"
    );
    transactions.outcome(2, waiting(&transactions, 2), FrameOutcome::Presented);
    transactions.ended(2);
    assert_eq!(transactions.state(1), Some(State::Idle));
    assert_eq!(transactions.state(2), Some(State::Idle));
    transactions.ended(2);
    for (window, calls) in [(1, &first), (2, &second)] {
        assert_eq!(
            calls
                .borrow()
                .iter()
                .filter(|call| **call == Call::Release)
                .count(),
            1,
            "window {window} is released once: {:?}",
            calls.borrow()
        );
    }
}

// A window whose workbench draws in a main page has no state, and its open transaction keeps the held windows held.
// contract: gpuikit.transaction-frames.window-without-frames-keeps-the-held-windows
#[test]
fn the_transaction_of_a_window_without_frames_keeps_the_held_windows() {
    let mut transactions = Transactions::default();
    let calls = attached(&mut transactions, 1);
    transactions.started(1);
    transactions.started(9);
    transactions.outcome(1, waiting(&transactions, 1), FrameOutcome::Presented);
    transactions.ended(1);
    assert_eq!(transactions.state(9), None);
    assert_eq!(transactions.state(1), Some(State::Held));
    transactions.ended(9);
    assert_eq!(transactions.state(1), Some(State::Idle));
    assert_eq!(calls.borrow().last(), Some(&Call::Release));
}

// A window that closes cancels its request or ends its hold.
// contract: gpuikit.transaction-frames.closed-window-cancels-its-request
#[test]
fn a_closed_window_cancels_its_request() {
    let mut transactions = Transactions::default();
    let calls = attached(&mut transactions, 1);
    transactions.started(1);
    let request = waiting(&transactions, 1);
    transactions.detach(1);
    assert_eq!(transactions.state(1), None);
    assert_eq!(
        *calls.borrow(),
        [Call::Request(request), Call::Cancel(request)]
    );
}
