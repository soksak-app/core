//! The transaction frames of the GPUI windows (docs/spec/hosts.md#gpuikit-decisions, K3). The adapter keeps one state for each
//! window that draws its workbench in GPUI: idle, open, framed or held, and each request and each hold belong to one open
//! transaction of the window. The host library delivers the start and the end of each layout transaction of the process, and
//! the adapter handles each in a later turn of the main thread, as a foreground task of GPUI, because the start runs inside the
//! preparation of the transaction.
//!
//! GPUI 0.3.15 has no interface for the frame request, its outcome or the hold of a window (V1 of K4), so the windows reach
//! them through [`WindowFrames`].

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// The outcome of a transaction frame: it presented inside the open Core Animation hold, or it did not present, with the reason
/// (no drawable; a render error).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the frame outcome of V1 comes with F1798-1-8")
)]
pub(crate) enum FrameOutcome {
    Presented,
    NotPresented(String),
}

/// The transaction frames of one GPUI window.
pub(crate) trait WindowFrames {
    /// Asks for the transaction frame `request`: the next frame of the window presents with the Core Animation transaction,
    /// and its outcome comes to [`Transactions::outcome`] once, unless a cancel of the request comes before the frame draws.
    fn request(&mut self, request: u64);
    /// Cancels the request before its frame draws.
    fn cancel(&mut self, request: u64);
    /// Holds the frames of the window: no frame draws while it is held.
    fn hold(&mut self);
    /// Ends the hold; the frames asked for meanwhile draw as one frame.
    fn release(&mut self);
}

/// The state of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// The window has no open transaction and no hold.
    Idle,
    /// The window has an open transaction and no request that waits.
    Open,
    /// The request of the transaction frame waits for its frame.
    Framed(u64),
    /// The transaction frame presented, and the window holds its frames until no transaction of the process is open.
    Held,
}

/// A window that draws its workbench in GPUI.
struct Window {
    state: State,
    frames: Box<dyn WindowFrames>,
}

/// The layout transactions of the process and the states of the windows that draw their workbench in GPUI.
#[derive(Default)]
pub(crate) struct Transactions {
    /// The windows of the process with an open transaction, those whose workbench draws in a main page among them.
    open: HashSet<usize>,
    /// The windows that draw their workbench in GPUI, by their native window.
    windows: HashMap<usize, Window>,
    /// The number of the last request.
    requests: u64,
}

impl Transactions {
    /// Adds window, which draws its workbench in GPUI, with its frames. A window that has an open transaction asks for its
    /// transaction frame.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the windows of F1798-1-6 draw their workbench in GPUI"
        )
    )]
    pub(crate) fn attach(&mut self, window: usize, frames: Box<dyn WindowFrames>) {
        self.windows.insert(
            window,
            Window {
                state: State::Idle,
                frames,
            },
        );
        if self.open.contains(&window) {
            self.set(window, State::Open);
            self.ask(window);
        }
    }

    /// Removes a window that closed: its waiting request is cancelled and its hold ends.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the windows of F1798-1-6 draw their workbench in GPUI"
        )
    )]
    pub(crate) fn detach(&mut self, window: usize) {
        let Some(mut removed) = self.windows.remove(&window) else {
            return;
        };
        match removed.state {
            State::Framed(request) => removed.frames.cancel(request),
            State::Held => removed.frames.release(),
            State::Idle | State::Open => {}
        }
    }

    /// The state of window, or None for a window that does not draw its workbench in GPUI.
    pub(crate) fn state(&self, window: usize) -> Option<State> {
        self.windows.get(&window).map(|entry| entry.state)
    }

    /// A preparation of window started: an idle or open window asks for its transaction frame. A framed window keeps the
    /// request that waits, and a held window draws no frame until its release.
    pub(crate) fn started(&mut self, window: usize) {
        self.open.insert(window);
        if matches!(self.state(window), Some(State::Idle | State::Open)) {
            self.set(window, State::Open);
            self.ask(window);
        }
    }

    /// The transaction of window ended: a request that waits is cancelled and the window returns to idle, and a held window
    /// stays held while another window of the process has an open transaction, because the Core Animation hold is shared by
    /// the process. When no transaction is open, each held window is released.
    pub(crate) fn ended(&mut self, window: usize) {
        self.open.remove(&window);
        if let Some(entry) = self.windows.get_mut(&window) {
            match entry.state {
                State::Framed(request) => {
                    entry.frames.cancel(request);
                    entry.state = State::Idle;
                }
                State::Open => entry.state = State::Idle,
                State::Idle | State::Held => {}
            }
        }
        if !self.open.is_empty() {
            return;
        }
        for entry in self.windows.values_mut() {
            if entry.state == State::Held {
                entry.frames.release();
                entry.state = State::Idle;
            }
        }
    }

    /// The frame of request of window drew with outcome. Only the transaction frame that presented while its request waited
    /// starts a hold; a frame that did not present starts none, and the window asks again while its transaction stays open.
    /// The outcome of a request that its transaction ended or that the window no longer waits for changes nothing, because
    /// the transaction it belongs to committed.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the frame outcome of V1 comes with F1798-1-8")
    )]
    pub(crate) fn outcome(&mut self, window: usize, request: u64, outcome: FrameOutcome) {
        if self.state(window) != Some(State::Framed(request)) {
            return;
        }
        match outcome {
            FrameOutcome::Presented => {
                if let Some(entry) = self.windows.get_mut(&window) {
                    entry.frames.hold();
                    entry.state = State::Held;
                }
            }
            FrameOutcome::NotPresented(reason) => {
                soksak_host::application_log::log_info(
                    "transaction frame",
                    format!(
                        "the transaction frame of window {window:#x} did not present: {reason}"
                    ),
                );
                self.set(window, State::Open);
                self.ask(window);
            }
        }
    }

    fn set(&mut self, window: usize, state: State) {
        if let Some(entry) = self.windows.get_mut(&window) {
            entry.state = state;
        }
    }

    /// Asks an open window for its transaction frame.
    fn ask(&mut self, window: usize) {
        self.requests += 1;
        let request = self.requests;
        if let Some(entry) = self.windows.get_mut(&window) {
            entry.frames.request(request);
            entry.state = State::Framed(request);
        }
    }
}

// The transactions of the process, which only the main thread of GPUI reads and changes.
thread_local! {
    static TRANSACTIONS: RefCell<Transactions> = RefCell::default();
}

/// Registers the observer of the layout transactions of the process in the host library. Each start and each end goes to the
/// transactions in a later turn of the main thread. Call it on the main thread.
pub(crate) fn observe() -> Result<(), String> {
    soksak_host::platform::current()?.observe_layout(
        Box::new(|window| later(Box::new(move |transactions| transactions.started(window)))),
        Box::new(|window| later(Box::new(move |transactions| transactions.ended(window)))),
    )
}

/// Runs work with the transactions of the process as a foreground task of GPUI.
fn later(work: Box<dyn FnOnce(&mut Transactions) + Send>) {
    if let Err(error) = crate::service::post(Box::new(move |_cx| {
        TRANSACTIONS.with_borrow_mut(work);
    })) {
        soksak_host::application_log::log_error("layout transaction", error);
    }
}

#[cfg(test)]
#[path = "../tests/transaction_frames/transaction_frames_test.rs"]
mod transaction_frames_test;
