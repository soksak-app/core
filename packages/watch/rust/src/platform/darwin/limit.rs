//! The raise of the soft limit of open descriptors: the kqueue watch holds a descriptor for each watched folder and file, and an
//! application on macOS starts with a soft limit of 256.

/// Sets the soft limit of open descriptors to the hard limit, capped by kern.maxfilesperproc, which setrlimit refuses to exceed.
pub(crate) fn raise_descriptor_limit() -> Result<(), String> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } != 0 {
        return Err(format!(
            "read the descriptor limit: {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut per_process: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    let name = c"kern.maxfilesperproc";
    if unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut per_process as *mut libc::c_int).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return Err(format!(
            "read kern.maxfilesperproc: {}",
            std::io::Error::last_os_error()
        ));
    }
    let want = limit.rlim_max.min(per_process as libc::rlim_t);
    if limit.rlim_cur >= want {
        return Ok(());
    }
    limit.rlim_cur = want;
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) } != 0 {
        return Err(format!(
            "raise the descriptor limit to {want}: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}
