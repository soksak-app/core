//! The process checks of the integration tests on Linux: signals to a process, its parent, its session, and its wait.

use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

/// The identifier of the parent process of this process.
pub fn parent_process_id() -> u32 {
    std::os::unix::process::parent_id()
}

/// Whether an ended process ended by SIGKILL.
pub fn ended_by_kill(status: ExitStatus) -> bool {
    status.signal() == Some(libc::SIGKILL)
}

/// Sends SIGKILL to the process pid.
pub fn kill_process(pid: i32) -> std::io::Result<()> {
    if unsafe { libc::kill(pid, libc::SIGKILL) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Sends SIGKILL to the child process pid, which the text name names, and reaps it. ESRCH and ECHILD mean that the process
/// has already ended and been reaped; any other error is returned.
pub fn kill_and_reap(pid: i32, name: &str) -> Result<(), String> {
    if unsafe { libc::kill(pid, libc::SIGKILL) } != 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            return Err(format!("ending {name} {pid}: {error}"));
        }
    }
    let mut status: libc::c_int = 0;
    if unsafe { libc::waitpid(pid, &mut status, 0) } < 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ECHILD) {
            return Err(format!("waiting for {name} {pid}: {error}"));
        }
    }
    Ok(())
}

/// Whether a process of this identifier exists, which signal 0 checks without sending a signal.
pub fn process_exists(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

/// Whether no process has the identifier pid: signal 0 fails with ESRCH.
pub fn process_reaped(pid: i32) -> bool {
    (unsafe { libc::kill(pid, 0) }) == -1
        && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// Whether the process pid leads a session of its own: its session is the session that it leads.
pub fn leads_own_session(pid: i32) -> std::io::Result<bool> {
    let session = unsafe { libc::getsid(pid) };
    if session == -1 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(session == pid)
    }
}

/// Whether a process of this identifier exists, which signal 0 checks without sending a signal: Ok(false) when no process has
/// it (ESRCH), and the error of any other failure.
pub fn process_probe(pid: i32) -> std::io::Result<bool> {
    if unsafe { libc::kill(pid, 0) } == 0 {
        return Ok(true);
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::ESRCH) {
        Ok(false)
    } else {
        Err(error)
    }
}

/// A process held from the read of its identifier. The system does not give the identifier of a process to another process
/// before the process is reaped, so the identifier holds it.
pub struct HeldProcess(i32);

/// Holds the running process pid; an identifier that no process has is an error.
pub fn hold_process(pid: i32) -> std::io::Result<HeldProcess> {
    if process_exists(pid) {
        Ok(HeldProcess(pid))
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("no process has the identifier {pid}"),
        ))
    }
}

impl HeldProcess {
    /// Whether the held process has been reaped: no process has its identifier.
    pub fn reaped(&self) -> bool {
        process_reaped(self.0)
    }
}
