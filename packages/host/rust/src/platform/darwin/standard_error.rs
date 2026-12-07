//! Replaces the standard error of the process with an open file (docs/spec/hosts.md#application-log).

use std::os::fd::AsRawFd;

pub fn replace(file: &std::fs::File) -> Result<(), String> {
    // SAFETY: file is an open descriptor, and dup2 replaces the standard error descriptor with a duplicate of it.
    if unsafe { libc::dup2(file.as_raw_fd(), libc::STDERR_FILENO) } < 0 {
        return Err(format!(
            "replace standard error: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// Installs the fatal signal and uncaught exception handlers of the native library (application_log.h).
pub fn install_fatal_handlers() {
    unsafe extern "C" {
        fn sp_log_install_fatal_handlers();
    }
    // SAFETY: the native function installs process-wide handlers and takes no arguments.
    unsafe { sp_log_install_fatal_handlers() }
}

/// Runs body and ends the process when an Objective-C exception leaves it, as an uncaught exception ends it: the native library
/// writes the record of the exception and aborts (`sp_log_end_on_exception` of application_log.h). Rust stops such an exception
/// at the start of its thread with an abort whose record names only `SIGABRT`, and the uncaught exception handler never runs
/// (docs/spec/diagnostics.md). A panic of body passes through unchanged.
pub fn end_on_exception<T, B: FnOnce() -> T>(body: B) -> T {
    unsafe extern "C-unwind" {
        fn sp_log_end_on_exception(
            body: extern "C-unwind" fn(*mut std::ffi::c_void),
            context: *mut std::ffi::c_void,
        );
    }
    /// The body and the place of its value, which run_body fills.
    struct Run<B, T> {
        body: Option<B>,
        value: Option<T>,
    }
    extern "C-unwind" fn run_body<B: FnOnce() -> T, T>(context: *mut std::ffi::c_void) {
        // SAFETY: context is the Run of the call below, which outlives the native call that passes it here once.
        let run = unsafe { &mut *context.cast::<Run<B, T>>() };
        if let Some(body) = run.body.take() {
            run.value = Some(body());
        }
    }
    let mut run = Run {
        body: Some(body),
        value: None,
    };
    // SAFETY: run_body takes the Run that context points to; the native function calls it once on this thread and returns, or
    // ends the process for an Objective-C exception, or passes a panic of body to this frame.
    unsafe { sp_log_end_on_exception(run_body::<B, T>, std::ptr::from_mut(&mut run).cast()) };
    run.value
        .expect("sp_log_end_on_exception returned without running the body")
}

#[cfg(test)]
#[path = "standard_error_test.rs"]
mod tests;
