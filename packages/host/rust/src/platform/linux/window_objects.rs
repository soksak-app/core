//! Counts the live library objects attached to windows and web views. The implementation is window_objects.c of packages/native,
//! through host_api_window_objects.h; it answers through the diagnostic callback window_objects_counted. It is included only in
//! diagnostic builds.

use std::collections::HashMap;
use std::ffi::c_long;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use super::super::WindowObjects;

/// The same layout as sp_window_objects of packages/native.
#[repr(C)]
struct Counts {
    window_compositions: c_long,
    surface_hosts: c_long,
    input_registrations: c_long,
}

unsafe extern "C" {
    fn countWhen(expected: *const Counts, handle: usize);
    fn endCountWait(handle: usize);
}

type Done = Box<dyn FnOnce(WindowObjects, bool) + Send>;

/// The done of each wait that has not answered, by the number that is its handle. A number is never used again, so an end
/// after the answer cannot end a later wait.
static WAITS: Mutex<Option<HashMap<usize, Done>>> = Mutex::new(None);
static NEXT: AtomicUsize = AtomicUsize::new(1);

/// The callback window_objects_counted: gives the count to the done of the wait of handle.
pub extern "C" fn counted(
    handle: usize,
    compositions: c_long,
    hosts: c_long,
    registrations: c_long,
    reached: bool,
) {
    let done = WAITS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waits, which the answer takes from; the panic hook
        // records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .remove(&handle);
    match done {
        Some(done) => done(
            WindowObjects {
                window_compositions: compositions as i64,
                surface_hosts: hosts as i64,
                input_registrations: registrations as i64,
            },
            reached,
        ),
        None => {
            eprintln!(
                "native callback window_objects_counted arrived for the handle {handle}, which no wait holds"
            );
            std::process::abort()
        }
    }
}

/// Gives done the count when it equals expected, or the count of now without expected, or the count when the returned end ends
/// the wait. Call it and the end on the main thread.
pub fn when(expected: Option<WindowObjects>, done: Done) -> super::super::WaitEnd {
    // The library copies expected during the call.
    let wanted = expected.map(|counts| Counts {
        window_compositions: counts.window_compositions as c_long,
        surface_hosts: counts.surface_hosts as c_long,
        input_registrations: counts.input_registrations as c_long,
    });
    let pointer = wanted
        .as_ref()
        .map_or(std::ptr::null(), |counts| counts as *const Counts);
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    WAITS
        .lock()
        // default: a lock that a panicking thread poisoned still holds the waits, which the registration extends; the panic
        // hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(handle, done);
    // SAFETY: the library copies expected and keeps the handle as a number, which it answers once through window_objects_counted.
    unsafe { countWhen(pointer, handle) }
    // SAFETY: the library ignores the end of a wait that answered.
    Box::new(move || unsafe { endCountWait(handle) })
}
