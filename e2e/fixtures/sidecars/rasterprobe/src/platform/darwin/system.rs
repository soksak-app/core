// The clock and the random bytes of the service on macOS.

unsafe extern "C" {
    fn clock_gettime_nsec_np(clock: libc::clockid_t) -> u64;
}

/// The monotonic clock of docs/spec/logging.md#event in nanoseconds: `CLOCK_UPTIME_RAW` on macOS.
pub fn monotonic_ns() -> u64 {
    // SAFETY: the call takes a clock id and returns its time.
    unsafe { clock_gettime_nsec_np(libc::CLOCK_UPTIME_RAW) }
}

/// Fills the buffer with random bytes of the system generator, which does not fail.
pub fn random_bytes(buffer: &mut [u8]) -> Result<(), String> {
    // SAFETY: the buffer holds the given number of bytes.
    unsafe { libc::arc4random_buf(buffer.as_mut_ptr().cast(), buffer.len()) };
    Ok(())
}
