// The random bytes of the service on macOS.

/// Fills the buffer with random bytes of the system generator, which does not fail.
pub fn random_bytes(buffer: &mut [u8]) -> Result<(), String> {
    // SAFETY: the buffer holds the given number of bytes.
    unsafe { libc::arc4random_buf(buffer.as_mut_ptr().cast(), buffer.len()) };
    Ok(())
}
