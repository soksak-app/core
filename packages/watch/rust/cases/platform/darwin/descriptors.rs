//! The descriptors of a process on macOS: /dev/fd counts them and RLIMIT_NOFILE limits them.

/// The soft and hard limits of open descriptors before a case set its own.
pub type Saved = libc::rlimit;

/// Counts the entries of /dev/fd; the read holds one descriptor of its own, the same in every count.
pub fn descriptor_count() -> Result<usize, String> {
    Ok(std::fs::read_dir("/dev/fd")
        .map_err(|error| format!("/dev/fd: {error}"))?
        .count())
}

pub fn limit_descriptors(limit: u64) -> Result<Saved, String> {
    let mut saved = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut saved) } != 0 {
        return Err(format!("getrlimit: {}", std::io::Error::last_os_error()));
    }
    let lowered = libc::rlimit {
        rlim_cur: limit as libc::rlim_t,
        rlim_max: saved.rlim_max,
    };
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &lowered) } != 0 {
        return Err(format!("setrlimit: {}", std::io::Error::last_os_error()));
    }
    Ok(saved)
}

pub fn restore_descriptors(saved: Saved) -> Result<(), String> {
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &saved) } != 0 {
        return Err(format!(
            "restore the descriptor limit: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
