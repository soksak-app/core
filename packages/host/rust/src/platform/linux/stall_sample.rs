//! The heartbeat and the sample of a stall of the host on Linux: the native library answers the heartbeat on the main thread in C
//! and reads the state of the default GLib main context (stall_watch.h), and it samples the kernel state and the stacks of every
//! thread of this process (stall_sample.h, docs/spec/hosts.md#linux-thread-sample).

use std::ffi::{CStr, CString, c_char, c_void};
use std::os::unix::ffi::OsStrExt;

unsafe extern "C" {
    fn sp_stall_heartbeat(now: *mut u64, answered: *mut u64);
    fn sp_stall_await_awake();
    fn sp_stall_schedule(priority: *mut i32, cpu_ns: *mut u64) -> i32;
    fn sp_stall_sample(path: *const c_char, error: *mut *mut c_char) -> bool;
    fn free(pointer: *mut c_void);
}

/// Writes the kernel state of every thread of this process and the stacks of the threads that answer the sample signal, sampled
/// for one second, to path.
pub fn sample_threads(path: &std::path::Path) -> Result<(), String> {
    let target = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| "thread sample: the path holds a NUL character".to_string())?;
    let mut error: *mut c_char = std::ptr::null_mut();
    // SAFETY: target is a NUL-terminated path, and error receives a text of the library on a failure.
    let sampled = unsafe { sp_stall_sample(target.as_ptr(), &mut error) };
    if error.is_null() {
        return if sampled {
            Ok(())
        } else {
            Err("the native library reported a failure without its error text".into())
        };
    }
    // SAFETY: the library answers a NUL-terminated text that it allocated with malloc, which is freed once.
    let reason = unsafe { CStr::from_ptr(error) }
        .to_string_lossy()
        .into_owned();
    unsafe { free(error.cast()) };
    Err(reason)
}

/// The time of the call and the time of the last answer, on the clock of `sp_mono_ns`.
pub fn stall_heartbeat() -> Result<(u64, u64), String> {
    let (mut now, mut answered) = (0u64, 0u64);
    // SAFETY: the library writes the two times.
    unsafe { sp_stall_heartbeat(&mut now, &mut answered) };
    Ok((now, answered))
}

/// Blocks while the main context waits for an event.
pub fn stall_await_awake() -> Result<(), String> {
    // SAFETY: the function takes no arguments.
    unsafe { sp_stall_await_awake() };
    Ok(())
}

/// The scheduling priority of this process and the CPU time of its threads, in nanoseconds.
pub fn stall_schedule() -> Result<(i32, u64), String> {
    let (mut priority, mut cpu) = (0i32, 0u64);
    // SAFETY: the library writes the priority and the time.
    let code = unsafe { sp_stall_schedule(&mut priority, &mut cpu) };
    if code != 0 {
        return Err(format!("process schedule: errno {code}"));
    }
    Ok((priority, cpu))
}

/// The state of the main thread as JSON {waits, turn_ms, frames}. The library of Linux records no turn of the main context and
/// reads no stack of the main thread at a stall, so the state is an error, which the stall record stores in `moment_error`.
pub fn stall_main_stack() -> Result<String, String> {
    Err("main thread state is not implemented on linux".into())
}
