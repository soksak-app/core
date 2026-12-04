//! The start of the native library in this process: the main-thread functions and the callback tables of the host (main_thread.h,
//! host_callbacks.h), installed once before the first call of the library, as the Linux module installs them.
//!
//! The operations of the library that the Go host of macOS also calls (host_api_*.h) run their body through `hostRunOnMain` and
//! their callbacks through `hostRunOnWorker`, and a call of either before its installation ends the process. Rust code of the host
//! runs on any thread, so the worker function runs each block on the calling thread. `hostRunOnMain` runs a block on the main
//! thread: on that thread it runs the block at once, and on another thread it hands the block to the main queue of the library and
//! waits until the block returned.

use std::ffi::{CStr, c_char};
use std::sync::OnceLock;

use block2::Block;

unsafe extern "C" {
    fn installMainThread(worker: usize, main: usize);
    fn mainThreadInstalled(worker: *mut bool, main: *mut bool);
    fn sp_host_callbacks_install(
        callbacks: *const super::callback_handlers::Callbacks,
    ) -> *const c_char;
    #[cfg(feature = "diagnostics")]
    fn sp_host_diagnostic_callbacks_install(
        callbacks: *const super::callback_handlers::DiagnosticCallbacks,
    ) -> *const c_char;
}

/// The result of the start, which every later call of `start` returns.
static STARTED: OnceLock<Result<(), String>> = OnceLock::new();

/// Installs the main-thread functions and the callback tables once. The functions are functions of this module and the tables are
/// statics, so they stay valid until the process ends, as the library requires.
pub fn start() -> Result<(), String> {
    STARTED
        .get_or_init(|| {
            // SAFETY: both functions have the form of the main-thread functions of main_thread.h and live as long as the process.
            unsafe {
                installMainThread(
                    run_on_worker as *const () as usize,
                    run_on_main as *const () as usize,
                )
            };
            let (mut worker, mut main) = (false, false);
            // SAFETY: the library writes the two flags.
            unsafe { mainThreadInstalled(&mut worker, &mut main) };
            if !worker || !main {
                return Err(format!(
                    "the native library did not install the main-thread functions (worker {worker}, main {main})"
                ));
            }
            // SAFETY: the table is a static whose functions live as long as the process; the library copies it.
            installed(
                "native callbacks",
                unsafe { sp_host_callbacks_install(&super::callback_handlers::CALLBACKS) },
            )?;
            #[cfg(feature = "diagnostics")]
            // SAFETY: as above, for the table of the diagnostic callbacks.
            installed("native diagnostic callbacks", unsafe {
                sp_host_diagnostic_callbacks_install(&super::callback_handlers::DIAGNOSTIC_CALLBACKS)
            })?;
            Ok(())
        })
        .clone()
}

/// Reads the answer of a table installation: NULL is success, and an error is a static text of the library.
fn installed(table: &str, failure: *const c_char) -> Result<(), String> {
    if failure.is_null() {
        return Ok(());
    }
    // SAFETY: the library answers a static NUL-terminated text.
    let reason = unsafe { CStr::from_ptr(failure) }.to_string_lossy();
    Err(format!("{table}: {reason}"))
}

/// Whether the calling thread is the main thread of the process.
pub fn is_main_thread() -> bool {
    // SAFETY: the call only reads the identity of the calling thread.
    unsafe { libc::pthread_main_np() != 0 }
}

/// The worker function of the library: the host has no worker thread of its own, so the block runs on the calling thread.
extern "C" fn run_on_worker(task: &Block<dyn Fn()>) {
    task.call(());
}

/// A block that another thread hands to the main thread. The block belongs to the waiting caller, which waits until the main
/// thread ran it.
struct Forwarded(*const Block<dyn Fn()>);

impl Forwarded {
    /// Runs the block.
    fn run(self) {
        // SAFETY: the caller waits until the block ran, so the block is alive while it runs.
        unsafe { &*self.0 }.call(());
    }
}

// SAFETY: the waiting caller keeps the block alive and does not run it until the main thread ran it.
unsafe impl Send for Forwarded {}

/// The main function of the library: a call on the main thread runs at once; a call on another thread runs on the main thread
/// through the main queue while the caller waits. A main queue that drops the call ends the process, because the library expects
/// the call to have run when this function returns.
extern "C" fn run_on_main(task: &Block<dyn Fn()>) {
    if is_main_thread() {
        task.call(());
        return;
    }
    let forwarded = Forwarded(task);
    let (ran, wait) = std::sync::mpsc::sync_channel::<()>(1);
    super::ui_queue::enqueue(Box::new(move || {
        forwarded.run();
        // The caller waits on the receiver until this send, so a failed send means the caller is gone while its call ran.
        if ran.send(()).is_err() {
            eprintln!(
                "hostRunOnMain: the caller of a native call stopped waiting before the main thread ran it"
            );
            std::process::abort();
        }
    }));
    if wait.recv().is_err() {
        eprintln!(
            "hostRunOnMain: the main queue dropped a call of the native library before the main thread ran it"
        );
        std::process::abort();
    }
}

#[cfg(test)]
#[path = "native_startup_test.rs"]
mod native_startup_test;
