//! Command line behavior on Windows. The configuration folder is %AppData% like os.UserConfigDir of Go (docs/spec/cli.md). A
//! behavior that is not implemented yet returns the error "<operation> is not implemented on windows".

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::Win32::System::Diagnostics::Debug::{
    FORMAT_MESSAGE_ARGUMENT_ARRAY, FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS,
    FormatMessageW,
};
use windows::core::{BOOL, PWSTR};

#[path = "application.rs"]
mod application;
#[cfg(test)]
#[path = "application_test.rs"]
mod application_test;
#[path = "hook.rs"]
mod hook;
#[path = "pipe.rs"]
pub mod pipe;
#[cfg(test)]
#[path = "process_wait_signal_test.rs"]
mod process_wait_signal_test;
#[path = "process.rs"]
mod process;
#[cfg(test)]
#[path = "setup_test.rs"]
mod setup_test;
#[path = "unsupported.rs"]
mod unsupported;
#[path = "user_path.rs"]
mod user_path;

#[cfg(test)]
#[path = "windows_test.rs"]
mod tests;

/// The language of the message that `system_error_text` asks for first: English (United States).
const ENGLISH_UNITED_STATES: u32 = 0x0409;

/// The number of UTF-16 units of the message buffer of `syscall.Errno` of Go.
const MESSAGE_UNITS: usize = 300;

/// The text of a Windows error code, as `Error` of `syscall.Errno` of the Go standard library writes it, so both sok write one
/// reason (contract cli.file.errors-name-the-path-and-the-reason): the message of the system in English (United States), the
/// message in the language of the system when the system has no English message, and `winapi error #<code>` when the system has
/// neither, each without its trailing line break. The standard library of Rust asks for the message in the language of the user
/// interface.
pub(crate) fn system_error_text(code: i32) -> String {
    let flags =
        FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_ARGUMENT_ARRAY | FORMAT_MESSAGE_IGNORE_INSERTS;
    let mut buffer = [0u16; MESSAGE_UNITS];
    // default: the contract takes the message in the language of the system when the system has no English message.
    for language in [ENGLISH_UNITED_STATES, 0] {
        // SAFETY: the buffer holds MESSAGE_UNITS units for the whole call, and FORMAT_MESSAGE_IGNORE_INSERTS reads no arguments.
        let length = unsafe {
            FormatMessageW(
                flags,
                None,
                code as u32,
                language,
                PWSTR(buffer.as_mut_ptr()),
                MESSAGE_UNITS as u32,
                None,
            )
        };
        if length != 0 {
            let text = String::from_utf16_lossy(&buffer[..length as usize]);
            return text.trim_end_matches(['\r', '\n']).to_string();
        }
    }
    format!("winapi error #{}", code as u32)
}

/// The Windows implementation. `volume_flags` answers the flags of the file system of the volume that holds a path, which the
/// implementation of the system reads with GetVolumeInformationW; a test of the judgement of a read-only volume gives a query of its
/// own, because a user without administrator rights cannot mount a read-only volume on Windows.
pub struct Windows {
    volume_flags: fn(&std::path::Path) -> Result<u32, String>,
}

/// Returns the Windows implementation.
pub(crate) fn native() -> std::sync::Arc<dyn super::Platform + Send + Sync> {
    std::sync::Arc::new(Windows::of_the_system())
}

/// A function that the next interrupt calls with the name of its signal.
type Interrupted = Box<dyn FnOnce(&'static str) + Send>;

/// The functions that wait for the next console control event, which the handler takes all at once.
static INTERRUPTED: Mutex<Vec<Interrupted>> = Mutex::new(Vec::new());

/// Whether the handler of the console control events is installed; it is installed once for the process.
static HANDLER: Mutex<bool> = Mutex::new(false);

impl Windows {
    /// The implementation with the queries of the system.
    pub(crate) fn of_the_system() -> Windows {
        Windows {
            volume_flags: process::volume_flags,
        }
    }

    /// Calls `interrupted` at the first console control event after this call, with the name of the signal that the Go runtime
    /// delivers for it: a Ctrl+C or a Ctrl+Break as `SIGINT`, and the close of the console, a logoff and a shutdown as `SIGTERM`.
    pub(super) fn on_interrupt(interrupted: Interrupted) -> Result<(), String> {
        INTERRUPTED
            .lock()
            // default: a lock that a panicking thread poisoned still holds the functions, which this call extends; the panic is
            // reported by the panic hook.
            .unwrap_or_else(PoisonError::into_inner)
            .push(interrupted);
        let mut installed = HANDLER
            .lock()
            // default: a lock that a panicking thread poisoned still holds whether the handler is installed.
            .unwrap_or_else(PoisonError::into_inner);
        if !*installed {
            // SAFETY: console_event is a function of the process for its whole life.
            unsafe { SetConsoleCtrlHandler(Some(console_event), true) }
                .map_err(|error| format!("cannot watch signals: SetConsoleCtrlHandler: {error}"))?;
            *installed = true;
        }
        Ok(())
    }

    /// The user configuration folder: %AppData%, as os.UserConfigDir of Go names it.
    pub(super) fn config_dir() -> Result<PathBuf, String> {
        let config = std::env::var_os("AppData")
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "%AppData% is not defined".to_string())?;
        crate::files::utf8_path(PathBuf::from(config))
            .map_err(|escaped| format!("%AppData% is not UTF-8: {escaped}"))
    }
}

/// The handler of the console control events, which the system calls on a thread of its own. Each waiting function runs on a thread
/// of its own. The handler of a Ctrl+C or Ctrl+Break event answers at once, and the process goes on. The system ends the process
/// when the handler of a close, logoff or shutdown event returns, and at the latest at the time limit of the event (HandlerRoutine),
/// so that handler does not return: the command reports the SIGTERM and ends the process itself, as the Go runtime blocks its
/// handler of these events. An event that finds no waiting function is not handled, so the default handler of the console ends
/// the process.
unsafe extern "system" fn console_event(event: u32) -> BOOL {
    let signal = match event {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => "SIGINT",
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT => "SIGTERM",
        _ => return false.into(),
    };
    let waiting = std::mem::take(
        &mut *INTERRUPTED
            .lock()
            // default: a lock that a panicking thread poisoned still holds the functions, which the event takes.
            .unwrap_or_else(PoisonError::into_inner),
    );
    if waiting.is_empty() {
        return false.into();
    }
    for interrupted in waiting {
        crate::routine::spawn_named("interrupt", move || interrupted(signal));
    }
    if signal == "SIGTERM" {
        loop {
            std::thread::park();
        }
    }
    true.into()
}
