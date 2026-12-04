// The clock and the random bytes of the service on Linux.

/// The monotonic clock of docs/spec/logging.md#event in nanoseconds: `CLOCK_MONOTONIC` on Linux.
pub fn monotonic_ns() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: the call writes the time into the timespec that lives through the call.
    let status = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    // CLOCK_MONOTONIC exists on every Linux system and the pointer is valid, so the call fails on no input.
    assert_eq!(
        status,
        0,
        "clock_gettime CLOCK_MONOTONIC: {}",
        std::io::Error::last_os_error()
    );
    time.tv_sec as u64 * 1_000_000_000 + time.tv_nsec as u64
}

/// Fills the buffer with random bytes of the kernel generator (`getrandom`), which blocks only until the generator is
/// initialized at boot.
pub fn random_bytes(buffer: &mut [u8]) -> Result<(), String> {
    let mut filled = 0;
    while filled < buffer.len() {
        let rest = &mut buffer[filled..];
        // SAFETY: the pointer and the length describe the unfilled part of the buffer.
        let count = unsafe { libc::getrandom(rest.as_mut_ptr().cast(), rest.len(), 0) };
        if count < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(format!("getrandom: {error}"));
        }
        filled += count as usize;
    }
    Ok(())
}
