//! Termination on Windows: the console control events and the quit request of the session. The first event requests a normal
//! termination, and the events after it end the process with the default handler of the console.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::Win32::System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, WINDOW_EX_STYLE, WM_ENDSESSION, WM_QUERYENDSESSION,
};
use windows::core::{BOOL, PCWSTR, w};

use super::application_log::log_error;
use super::ui_thread::class_window;

/// The signal numbers that the quit receives, as the Go runtime delivers the same events: a Ctrl+C or a Ctrl+Break as SIGINT, and the
/// close of the console, a logoff and a shutdown as SIGTERM.
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;

/// The function that the first event calls, with the signal and the sender, which Windows does not name.
type Quit = Box<dyn Fn(i32, i32) + Send>;

/// The quit until the first event takes it; an event that finds none passes on to the default handler.
static QUIT: Mutex<Option<Quit>> = Mutex::new(None);

pub fn on_termination(quit: Quit) -> Result<(), String> {
    *QUIT
        .lock()
        // default: a lock that a panicking thread poisoned still holds the quit, which this call replaces; the panic hook records
        // the panic.
        .unwrap_or_else(PoisonError::into_inner) = Some(quit);
    // SAFETY: handler is a function of the process for its whole life.
    unsafe { SetConsoleCtrlHandler(Some(handler), true) }
        .map_err(|error| format!("termination events: SetConsoleCtrlHandler: {error}"))
}

/// The handler of the console control events, which the system calls on a thread of its own. The quit runs on a thread of its own, so
/// the handler answers at once: the system ends a process whose handler of a close, logoff or shutdown does not return.
unsafe extern "system" fn handler(event: u32) -> BOOL {
    let signal = match event {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => SIGINT,
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT => SIGTERM,
        _ => return false.into(),
    };
    let quit = QUIT
        .lock()
        // default: a lock that a panicking thread poisoned still holds the quit, which the first event takes; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    let Some(quit) = quit else {
        return false.into();
    };
    if let Err(error) = std::thread::Builder::new()
        .name("termination".into())
        .spawn(move || quit(signal, 0))
    {
        super::application_log::log_error(&format!("termination signal {signal}"), error);
        return false.into();
    }
    true.into()
}

// The quit request of the session on Windows: a logoff or a shutdown asks each top-level window with WM_QUERYENDSESSION whether
// the session may end, and tells it with WM_ENDSESSION whether it ends. A message-only window receives no such broadcast, so the
// host creates a hidden top-level window on the UI thread for them. The first query calls quit, holds the end of the session with
// a reason that the system shows (ShutdownBlockReasonCreate) and answers that the session may not end yet; the system waits for
// the application while the reason holds. answer_quit_requests removes the reason after the save, so the system continues when
// the process ended, and cancel_quit_requests removes it when a window keeps a modified tab. A WM_ENDSESSION that ends the
// session ends the process.

/// The reason that the system shows while the host holds the end of the session.
const QUIT_REASON: PCWSTR = w!("The application saves its open windows.");

/// The function that holds or releases the end of the session.
type Hold = Box<dyn Fn() -> Result<(), String>>;

/// The quit request of the session that the window received. The UI thread owns it.
pub(super) struct QuitRequestState {
    pub(super) block: Hold,
    pub(super) unblock: Hold,
    pub(super) exit: Box<dyn Fn(i32)>,
    /// A query whose answer the host has not given.
    pending: bool,
    /// The save after a query ended.
    answered: bool,
}

impl QuitRequestState {
    pub(super) fn new(block: Hold, unblock: Hold, exit: Box<dyn Fn(i32)>) -> Self {
        Self {
            block,
            unblock,
            exit,
            pending: false,
            answered: false,
        }
    }

    /// Answers WM_QUERYENDSESSION: true lets the session end, false holds it. The second value tells whether the query starts a
    /// quit, which the caller runs after it released the state.
    pub(super) fn query(&mut self) -> (bool, bool) {
        if self.answered {
            return (true, false);
        }
        if self.pending {
            return (false, false);
        }
        self.pending = true;
        if let Err(error) = (self.block)() {
            log_error("quit request", error);
        }
        (false, true)
    }

    /// Removes the reason of a pending query and tells whether one was pending.
    fn release(&mut self) -> bool {
        if !self.pending {
            return false;
        }
        self.pending = false;
        if let Err(error) = (self.unblock)() {
            log_error("quit request", error);
        }
        true
    }

    /// Lets the session end after the save.
    pub(super) fn answer(&mut self) {
        if self.release() {
            self.answered = true;
        }
    }

    /// Lets the session continue with the application.
    pub(super) fn cancel(&mut self) {
        self.release();
    }

    /// Handles WM_ENDSESSION: a session that ends ends the process, with status 1 when the save had not ended.
    pub(super) fn end(&mut self, ending: bool) {
        if !ending {
            return;
        }
        if self.answered {
            (self.exit)(0);
            return;
        }
        log_error(
            "quit request",
            "the session ended before the save of the windows ended",
        );
        (self.exit)(1);
    }
}

/// The state of the quit requests and the quit of the host.
struct QuitRequests {
    state: RefCell<QuitRequestState>,
    quit: Box<dyn Fn(i32, String)>,
}

thread_local! {
    /// The quit requests of the UI thread, which owns their window.
    static QUIT_REQUESTS: RefCell<Option<Rc<QuitRequests>>> = const { RefCell::new(None) };
}

fn quit_requests() -> Option<Rc<QuitRequests>> {
    QUIT_REQUESTS.with(|requests| requests.borrow().clone())
}

unsafe extern "system" fn quit_window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let requests = match message {
        WM_QUERYENDSESSION | WM_ENDSESSION => quit_requests(),
        _ => None,
    };
    let Some(requests) = requests else {
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    };
    if message == WM_ENDSESSION {
        requests.state.borrow_mut().end(wparam.0 != 0);
        return LRESULT(0);
    }
    let (may_end, quit) = requests.state.borrow_mut().query();
    if quit {
        (requests.quit)(0, String::new());
    }
    LRESULT(may_end as isize)
}

/// Creates the window of the quit requests of the session. quit receives no sender, because Windows names none. Call it on the
/// UI thread.
pub fn on_quit_request(quit: Box<dyn Fn(i32, String)>) -> Result<(), String> {
    if quit_requests().is_some() {
        return Err("the quit request handler is already registered".into());
    }
    let window = class_window(
        w!("soksak-quit-request"),
        Some(quit_window_proc),
        "quit request window",
        None,
        WINDOW_EX_STYLE(0),
    )
    .map_err(|error| format!("failed to register the quit request handler: {error}"))?;
    let state = QuitRequestState::new(
        Box::new(move || {
            // SAFETY: the window belongs to this thread and lives for the process.
            unsafe { ShutdownBlockReasonCreate(window, QUIT_REASON) }
                .map_err(|error| format!("ShutdownBlockReasonCreate: {error}"))
        }),
        Box::new(move || {
            // SAFETY: as above.
            unsafe { ShutdownBlockReasonDestroy(window) }
                .map_err(|error| format!("ShutdownBlockReasonDestroy: {error}"))
        }),
        Box::new(|code| std::process::exit(code)),
    );
    QUIT_REQUESTS.with(|requests| {
        *requests.borrow_mut() = Some(Rc::new(QuitRequests {
            state: RefCell::new(state),
            quit,
        }))
    });
    Ok(())
}

/// -1: Windows names no event of the menu or of a key that asked for a quit.
pub fn quit_event_type() -> i32 {
    -1
}

/// Lets the session end after the save. Call it on the UI thread.
pub fn answer_quit_requests() {
    if let Some(requests) = quit_requests() {
        requests.state.borrow_mut().answer();
    }
}

/// Lets the session continue with the application. Call it on the UI thread.
pub fn cancel_quit_requests() {
    if let Some(requests) = quit_requests() {
        requests.state.borrow_mut().cancel();
    }
}

#[cfg(test)]
#[path = "termination_test.rs"]
mod tests;
