// The random bytes of the service on Linux.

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
