//! Termination on Windows: the console control events. The first event requests a normal termination, and the events after it end
//! the process with the default handler of the console.

use std::sync::{Mutex, PoisonError};

use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::core::BOOL;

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
        crate::application_log::log_error(&format!("termination signal {signal}"), error);
        return false.into();
    }
    true.into()
}
