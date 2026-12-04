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

/// Installs the fatal signal handlers of the native library (application_log.h).
pub fn install_fatal_handlers() {
    unsafe extern "C" {
        fn sp_log_install_fatal_handlers();
    }
    // SAFETY: the native function installs process-wide handlers and takes no arguments.
    unsafe { sp_log_install_fatal_handlers() }
}

#[cfg(test)]
#[path = "standard_error_test.rs"]
mod tests;
