//! Waits for the end of a process for the diagnostic methods: a thread waits for the handle of the process, which the system
//! signals when the process ends, and for an event that the end of the wait sets. It is included only in diagnostic builds.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{Arc, Mutex, PoisonError};

use ::windows::Win32::Foundation::{ERROR_INVALID_PARAMETER, HANDLE, WAIT_OBJECT_0};
use ::windows::Win32::System::Threading::{
    CreateEventW, INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent, WaitForMultipleObjects,
};
use ::windows::core::PCWSTR;

type Done = Box<dyn FnOnce(bool) + Send>;

/// One wait: done until the UI thread or the end takes it, and the event that ends the thread of the wait.
struct ExitWait {
    done: Mutex<Option<Done>>,
    stop: Option<OwnedHandle>,
}

impl ExitWait {
    /// Takes done once.
    fn take(&self) -> Option<Done> {
        self.done
            .lock()
            // default: the lock holds one Option that a take replaces whole, so a panic leaves it whole.
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

/// Gives exited to done of wait on the UI thread, unless the end answered first.
fn answer(wait: &Arc<ExitWait>, exited: bool) {
    let wait = Arc::clone(wait);
    let posted = super::ui_thread::post(Box::new(move || {
        if let Some(done) = wait.take() {
            done(exited);
        }
    }));
    if let Err(error) = posted {
        crate::application_log::log_error("process exit wait", error);
    }
}

/// Answers done when the process pid ends or the returned end ends the wait. Call it and the end on the UI thread. A process
/// that does not exist has ended; `OpenProcess` answers `ERROR_INVALID_PARAMETER` for it.
pub fn when_exited(pid: i32, done: Done) -> Result<super::super::WaitEnd, String> {
    let id = u32::try_from(pid).map_err(|_| format!("process {pid} is out of range"))?;
    // SAFETY: the call opens the process by its id.
    let process = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) } {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => {
            let wait = Arc::new(ExitWait {
                done: Mutex::new(Some(done)),
                stop: None,
            });
            answer(&wait, true);
            return Ok(end_of(wait));
        }
        Err(error) => return Err(format!("process exit wait {pid}: {error}")),
    };
    // SAFETY: the process is a new handle that nothing else owns.
    let process = unsafe { OwnedHandle::from_raw_handle(process.0) };
    // SAFETY: an event without attributes and name.
    let stop = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
        .map_err(|error| format!("process exit wait {pid}: {error}"))?;
    // SAFETY: the event is a new handle that nothing else owns.
    let stop = unsafe { OwnedHandle::from_raw_handle(stop.0) };
    // The wait owns the event, and the thread holds the wait, so the address stays an open handle while the thread waits.
    let stop_address = stop.as_raw_handle() as isize;
    let wait = Arc::new(ExitWait {
        done: Mutex::new(Some(done)),
        stop: Some(stop),
    });
    let waiter = Arc::clone(&wait);
    crate::routine::spawn_named("process-exit-wait", move || {
        let handles = [
            HANDLE(process.as_raw_handle()),
            HANDLE(stop_address as *mut _),
        ];
        // SAFETY: both handles stay open while the thread holds the wait and the process.
        let event = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        answer(&waiter, event == WAIT_OBJECT_0);
    });
    Ok(end_of(wait))
}

/// The end of wait: it answers false to a wait that has not answered and sets its stop event; an end after the answer does
/// nothing.
fn end_of(wait: Arc<ExitWait>) -> super::super::WaitEnd {
    Box::new(move || {
        let Some(done) = wait.take() else {
            return;
        };
        done(false);
        if let Some(stop) = &wait.stop {
            // SAFETY: the wait owns the event, which stays open while it lives.
            if let Err(error) = unsafe { SetEvent(HANDLE(stop.as_raw_handle())) } {
                crate::application_log::log_error("process exit wait", error.to_string());
            }
        }
    })
}

#[cfg(test)]
#[path = "process_exit_test.rs"]
mod tests;
