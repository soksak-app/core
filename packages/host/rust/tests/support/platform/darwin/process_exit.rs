//! The wait of the integration tests for the exit of a process that is not their child, on macOS: the process exit event of kqueue.

/// Waits for the exit of the process pid, which need not be a child of the test; a process that is gone already has exited too
/// (ESRCH). It panics on any other error of the watch.
pub fn wait_exited(pid: i32) {
    let queue = unsafe { libc::kqueue() };
    assert!(queue >= 0, "kqueue: {}", std::io::Error::last_os_error());
    let change = libc::kevent {
        ident: pid as libc::uintptr_t,
        filter: libc::EVFILT_PROC,
        flags: libc::EV_ADD | libc::EV_ONESHOT,
        fflags: libc::NOTE_EXIT,
        data: 0,
        udata: std::ptr::null_mut(),
    };
    let mut event: libc::kevent = unsafe { std::mem::zeroed() };
    let result = loop {
        let count = unsafe { libc::kevent(queue, &change, 1, &mut event, 1, std::ptr::null()) };
        if count >= 0 {
            break Ok(count);
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::EINTR) {
            break Err(error);
        }
    };
    unsafe { libc::close(queue) };
    match result {
        Err(error) if error.raw_os_error() == Some(libc::ESRCH) => {}
        Err(error) => panic!("watch the exit of process {pid}: {error}"),
        Ok(1)
            if event.flags & libc::EV_ERROR != 0 && event.data != libc::ESRCH as libc::intptr_t =>
        {
            panic!(
                "watch the exit of process {pid}: {}",
                std::io::Error::from_raw_os_error(event.data as i32)
            )
        }
        Ok(_) => {}
    }
}
