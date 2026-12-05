//! The wait of the integration tests for the exit of a process that is not their child, on Linux: a pidfd, which becomes readable
//! when the process exits and does not reap it.

/// Waits for the exit of the process pid, which need not be a child of the test; a process that is gone already has exited too,
/// and pidfd_open refuses it with ESRCH. A signal interrupts the poll with EINTR, and the wait starts again, because the process
/// has not ended. It panics on any other error of the watch.
pub fn wait_exited(pid: i32) {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if fd < 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            return;
        }
        panic!("watch the exit of process {pid}: {error}");
    }
    let fd = fd as libc::c_int;
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let result = loop {
        if unsafe { libc::poll(&mut poll, 1, -1) } >= 0 {
            break Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::EINTR) {
            break Err(error);
        }
    };
    unsafe { libc::close(fd) };
    if let Err(error) = result {
        panic!("watch the exit of process {pid}: {error}");
    }
}
