//! Command line behavior on Windows. The configuration folder is %AppData% like os.UserConfigDir of Go (docs/spec/cli.md). A
//! behavior that is not implemented yet returns the error "<operation> is not implemented on windows".

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::core::BOOL;

#[path = "pipe.rs"]
pub mod pipe;
#[path = "process.rs"]
mod process;
#[path = "unsupported.rs"]
mod unsupported;

#[cfg(test)]
#[path = "windows_test.rs"]
mod tests;

/// The Windows implementation.
pub struct Windows;

/// Returns the Windows implementation.
pub(crate) fn native() -> std::sync::Arc<dyn super::Platform + Send + Sync> {
    std::sync::Arc::new(Windows)
}

/// A function that the next interrupt calls with the name of its signal.
type Interrupted = Box<dyn FnOnce(&'static str) + Send>;

/// The functions that wait for the next console control event, which the handler takes all at once.
static INTERRUPTED: Mutex<Vec<Interrupted>> = Mutex::new(Vec::new());

/// Whether the handler of the console control events is installed; it is installed once for the process.
static HANDLER: Mutex<bool> = Mutex::new(false);

impl Windows {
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
/// of its own, so the handler answers at once: the system ends a process whose handler of a close, logoff or shutdown does not
/// return. An event that finds no waiting function is not handled, so the default handler of the console ends the process.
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
    true.into()
}
