//! Termination signals and the termination request of the session (host_api_termination.h). The first signal requests a normal
//! termination, and the signals after it end the process with the default action.

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_int};

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use signal_hook::low_level::emulate_default_handler;

unsafe extern "C" {
    fn sp_termination_signals_record() -> c_int;
    fn sp_termination_signal_sender(signal: c_int) -> c_int;
    fn installQuitRequest() -> bool;
    fn main_sp_quit_request_answer();
    fn main_sp_quit_request_cancel();
    fn main_sp_quit_request_event_type() -> c_int;
}

pub fn on_termination(quit: Box<dyn Fn(i32, i32) + Send>) -> Result<(), String> {
    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP]).map_err(|e| e.to_string())?;
    // The recorder of the senders is installed after the handler of signal-hook, so it passes each signal on to it.
    // SAFETY: the function takes no arguments.
    let recorded = unsafe { sp_termination_signals_record() };
    if recorded != 0 {
        return Err(format!(
            "record the senders of termination signals: sigaction: {}",
            std::io::Error::from_raw_os_error(recorded)
        ));
    }
    std::thread::Builder::new()
        .name("termination".into())
        .spawn(move || {
            let mut received = signals.forever();
            let Some(signal) = received.next() else {
                return;
            };
            // SAFETY: the function reads the sender that the recorder stored for the signal.
            quit(signal, unsafe { sp_termination_signal_sender(signal) });
            // The next signal ends the process with the default action. It can end the process even if the save during
            // termination stops.
            for signal in received {
                if let Err(error) = emulate_default_handler(signal) {
                    crate::application_log::log_error(
                        &format!("termination signal {signal}"),
                        error,
                    );
                }
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The function that receives a termination request: the signal and the name of its sender.
type QuitRequest = Box<dyn Fn(i32, String)>;

thread_local! {
    /// The function of the termination request, held on the main thread, on which the library delivers the request.
    static QUIT_REQUEST: RefCell<Option<QuitRequest>> = const { RefCell::new(None) };
}

/// The callback quit_request: copies the borrowed name of the sender and gives the request to the function of on_quit_request.
pub extern "C" fn quit_requested(sender_pid: c_int, sender: *mut c_char) {
    let sender = if sender.is_null() {
        String::new()
    } else {
        // SAFETY: the library passes a NUL-terminated text that it holds during the call.
        unsafe { CStr::from_ptr(sender) }
            .to_string_lossy()
            .into_owned()
    };
    let delivered = QUIT_REQUEST.with(|request| match request.borrow().as_ref() {
        Some(quit) => {
            quit(sender_pid, sender.clone());
            true
        }
        None => false,
    });
    if !delivered {
        eprintln!(
            "native callback quit_request of process {sender_pid} {sender:?} arrived on a thread without the termination request handler"
        );
        std::process::abort();
    }
}

/// The type of the event that the application handles now, -1 without one. Call it on the main thread.
pub fn quit_event_type() -> i32 {
    // SAFETY: the function takes no arguments.
    unsafe { main_sp_quit_request_event_type() }
}

/// Installs the one termination request handler of the session. A second installation is refused before the handler is replaced,
/// so the handler of the installed monitor stays. Call it on the main thread, which receives the requests.
pub fn on_quit_request(quit: Box<dyn Fn(i32, String)>) -> Result<(), String> {
    let installed = QUIT_REQUEST.with(|request| {
        let mut request = request.borrow_mut();
        if request.is_some() {
            return true;
        }
        *request = Some(quit);
        false
    });
    if installed {
        return Err("the quit request handler is already installed".into());
    }
    // SAFETY: the function takes no arguments.
    if unsafe { installQuitRequest() } {
        Ok(())
    } else {
        QUIT_REQUEST.with(|request| *request.borrow_mut() = None);
        Err("failed to register the quit request handler".into())
    }
}

/// Answers the termination request that was received with a refusal.
pub fn cancel_quit_requests() {
    // SAFETY: the function takes no arguments.
    unsafe { main_sp_quit_request_cancel() }
}

/// Answers the termination request that was received without an error.
pub fn answer_quit_requests() {
    // SAFETY: the function takes no arguments.
    unsafe { main_sp_quit_request_answer() }
}
