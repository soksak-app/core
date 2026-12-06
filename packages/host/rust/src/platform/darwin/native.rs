//! The start of the native library in this process: the main-thread functions and the callback tables of the host (main_thread.h,
//! host_callbacks.h), installed once before the first call of the library, as the Linux module installs them.
//!
//! The operations of the library that the Go host of macOS also calls (host_api_*.h) run their body through `hostRunOnMain` and
//! their callbacks through `hostRunOnWorker`, and a call of either before its installation ends the process. Rust code of the host
//! runs on any thread, so the worker function runs each block on the calling thread. `hostRunOnMain` runs a block on the main
//! thread: on that thread it runs the block at once, and on another thread it hands the block to the main queue of the library and
//! waits until the block returned.
//!
//! The host binds no Objective-C, so it runs a block of the library through `sp_block_run`, and it passes a Rust function to a
//! function of the library that takes a block as a `FunctionBlock` of the constructors of `function_block.h`.

use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;

unsafe extern "C" {
    fn sp_block_run(block: *mut c_void);
    fn sp_block_release(block: *mut c_void);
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
extern "C" fn run_on_worker(task: *mut c_void) {
    // SAFETY: the library passes a block without arguments that stays alive until this function returns.
    unsafe { sp_block_run(task) }
}

/// A block that another thread hands to the main thread. The block belongs to the waiting caller, which waits until the main
/// thread ran it.
struct Forwarded(*mut c_void);

impl Forwarded {
    /// Runs the block.
    fn run(self) {
        // SAFETY: the caller waits until the block ran, so the block is alive while it runs.
        unsafe { sp_block_run(self.0) }
    }
}

// SAFETY: the waiting caller keeps the block alive and does not run it until the main thread ran it.
unsafe impl Send for Forwarded {}

/// The main function of the library: a call on the main thread runs at once; a call on another thread runs on the main thread
/// through the main queue while the caller waits. A main queue that drops the call ends the process, because the library expects
/// the call to have run when this function returns.
extern "C" fn run_on_main(task: *mut c_void) {
    if is_main_thread() {
        // SAFETY: the library passes a block without arguments that stays alive until this function returns.
        unsafe { sp_block_run(task) };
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

/// A heap block of the library that calls a Rust function (`function_block.h`). The block owns the function and drops it when
/// the library released its last copy; dropping the `FunctionBlock` releases the copy of the host, so a function of the library
/// that keeps the block holds a copy of its own.
pub struct FunctionBlock(*mut c_void);

impl FunctionBlock {
    /// The block, which a function of the library takes as its block argument.
    pub fn as_ptr(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for FunctionBlock {
    fn drop(&mut self) {
        // SAFETY: the block is the copy that the constructor returned to the host, which is released once here.
        unsafe { sp_block_release(self.0) }
    }
}

/// Drops the function that a block owns, when the library released the last copy of the block.
extern "C" fn release_function<F>(context: *mut c_void) {
    // SAFETY: context is the box that the constructor of the block leaked, which the library releases once.
    drop(unsafe { Box::from_raw(context.cast::<F>()) });
}

/// Declares one constructor of `function_block.h` and the Rust function that makes a `FunctionBlock` with it: each argument of
/// the block passes to the Rust function.
macro_rules! function_blocks {
    ($($name:ident: $native:ident($($argument:ident: $type:ty),*);)*) => {
        unsafe extern "C" {
            $(
                fn $native(
                    function: extern "C" fn(*mut c_void $(, $type)*),
                    context: *mut c_void,
                    release: extern "C" fn(*mut c_void),
                ) -> *mut c_void;
            )*
        }
        $(
            /// The block of function (`function_block.h`).
            pub fn $name<F: Fn($($type),*) + 'static>(function: F) -> FunctionBlock {
                extern "C" fn call<F: Fn($($type),*)>(context: *mut c_void $(, $argument: $type)*) {
                    // SAFETY: context is the box of the function, which the block owns while it can call this function.
                    let function = unsafe { &*context.cast::<F>() };
                    function($($argument),*)
                }
                let context = Box::into_raw(Box::new(function)).cast::<c_void>();
                // SAFETY: both functions live as long as the process, and the block owns context until it calls the release.
                let block = unsafe { $native(call::<F>, context, release_function::<F>) };
                if block.is_null() {
                    // The constructor refuses only a missing function or release, which this call always passes.
                    panic!(concat!(stringify!($native), " returned no block"));
                }
                FunctionBlock(block)
            }
        )*
    };
}

function_blocks! {
    block_void: sp_block_void();
    block_int: sp_block_int(value: i32);
    block_bool: sp_block_bool(value: bool);
    block_text: sp_block_text(text: *const c_char);
    block_pointer: sp_block_pointer(pointer: *mut c_void);
    block_int_text: sp_block_int_text(value: i32, text: *const c_char);
    block_double_text: sp_block_double_text(value: f64, text: *const c_char);
    block_u64_text: sp_block_u64_text(value: u64, text: *const c_char);
    block_text_u64: sp_block_text_u64(text: *const c_char, value: u64);
}

#[cfg(test)]
#[path = "native_startup_test.rs"]
mod native_startup_test;
