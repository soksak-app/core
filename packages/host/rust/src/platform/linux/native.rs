//! The start of the shared native library in this process: the main-thread functions and the callback table of the host
//! (main_thread_linux.h, host_callbacks.h), installed once before the first call of the library.
//!
//! Rust code of the host runs on any thread, and the native library calls the host through `hostRunOnWorker`, so the worker
//! function runs each task on the calling thread. `hostRunOnMain` runs a call of the library on the main thread, the thread that
//! runs the default GLib main context: on that thread it runs the call at once, and on another thread it hands the call to the
//! UI queue of the library and waits until the call returned.

use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;

/// A task of the main-thread functions (main_thread_linux.h): a C function with its context pointer.
type Task = unsafe extern "C" fn(context: *mut c_void);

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

/// Installs the main-thread functions and the callback tables once. The tables are statics, so their functions stay valid until
/// the process ends, as the library requires.
pub fn start() -> Result<(), String> {
    STARTED
        .get_or_init(|| {
            // SAFETY: both functions have the form sp_main_thread_function and live as long as the process.
            unsafe { installMainThread(run_on_worker as *const () as usize, run_on_main as *const () as usize) };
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

/// Whether the calling thread is the main thread of the process, whose thread identifier is the process identifier.
pub fn is_main_thread() -> bool {
    // SAFETY: both calls only read identifiers of the calling thread and process.
    unsafe { libc::gettid() == libc::getpid() }
}

/// The worker function of the library: the host has no worker thread of its own, so the task runs on the calling thread.
extern "C" fn run_on_worker(task: Task, context: *mut c_void) {
    // SAFETY: the library passes a task and the context that the task takes.
    unsafe { task(context) }
}

/// The context pointer of a task that another thread hands to the main thread. The task and its context belong to the waiting
/// caller, which waits until the main thread ran the task.
struct Forwarded {
    task: Task,
    context: *mut c_void,
}

impl Forwarded {
    /// Runs the task with its context.
    fn run(self) {
        // SAFETY: the caller waits until the task ran, so the context is alive while the task runs.
        unsafe { (self.task)(self.context) }
    }
}

// SAFETY: the waiting caller keeps the context alive and does not touch it until the main thread ran the task.
unsafe impl Send for Forwarded {}

/// The main function of the library: a call on the main thread runs at once; a call on another thread runs on the main thread
/// through the UI queue while the caller waits. A UI queue that drops the call ends the process, because the library expects the
/// call to have run when this function returns.
extern "C" fn run_on_main(task: Task, context: *mut c_void) {
    if is_main_thread() {
        // SAFETY: the library passes a task and the context that the task takes.
        unsafe { task(context) };
        return;
    }
    let forwarded = Forwarded { task, context };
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
            "hostRunOnMain: the UI queue dropped a call of the native library before the main thread ran it"
        );
        std::process::abort();
    }
}

#[cfg(test)]
#[path = "native_test.rs"]
mod native_test;
