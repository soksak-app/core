//! Waits for the end of a process. The implementation is process_exit.c of packages/native, which reads the process file
//! descriptor of the kernel, through host_api_process_exit.h; it answers through the diagnostic callback process_exit_answered.
//! It is included only in diagnostic builds.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

unsafe extern "C" {
    fn whenExited(pid: i32, handle: usize);
    fn endExitWait(handle: usize);
}

type Done = Box<dyn FnOnce(bool) + Send>;

/// The done of each wait that has not answered, by the number that is its handle. A number is never used again, so an end
/// after the answer cannot end a later wait.
static WAITS: Mutex<Option<HashMap<usize, Done>>> = Mutex::new(None);
static NEXT: AtomicUsize = AtomicUsize::new(1);

/// The callback process_exit_answered: gives the answer to the done of the wait of handle.
pub extern "C" fn answered(handle: usize, exited: bool) {
    let done = WAITS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waits, which the answer takes from; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .remove(&handle);
    match done {
        Some(done) => done(exited),
        None => {
            eprintln!(
                "native callback process_exit_answered arrived for the handle {handle}, which no wait holds"
            );
            std::process::abort()
        }
    }
}

/// Answers done when the process pid ends or the returned end ends the wait. Call it and the end on the main thread.
pub fn when_exited(pid: i32, done: Done) -> super::super::WaitEnd {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    WAITS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waits, which the registration extends; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(handle, done);
    // SAFETY: the library keeps the handle as a number and answers it once through process_exit_answered.
    unsafe { whenExited(pid, handle) }
    // SAFETY: the library ignores the end of a wait that answered.
    Box::new(move || unsafe { endExitWait(handle) })
}
