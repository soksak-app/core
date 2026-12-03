//! The heartbeat of a stall of the host on Linux: the native library answers the heartbeat on the main thread in C and reads the
//! state of the default GLib main context (stall_watch.h). The sample of the stacks of every thread is not implemented on Linux
//! (unsupported).

unsafe extern "C" {
    fn sp_stall_heartbeat(now: *mut u64, answered: *mut u64);
    fn sp_stall_await_awake();
    fn sp_stall_schedule(priority: *mut i32, cpu_ns: *mut u64) -> i32;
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
