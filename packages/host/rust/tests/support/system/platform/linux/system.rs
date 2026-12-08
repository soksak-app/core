//! The system calls of the integration tests on Linux that the host library does not offer: the local socket (local_socket.rs),
//! the file facilities (files.rs), FIFOs (fifo.rs), the checks of processes (processes.rs), and here the signals and sessions of
//! processes and the local time. The tests call these functions instead of the Unix extensions of the standard library and libc,
//! so the tests compile on every system.

use std::ffi::CString;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;

#[path = "fifo.rs"]
mod fifo;
#[path = "files.rs"]
mod files;
#[path = "local_socket.rs"]
mod local_socket;
#[path = "processes.rs"]
mod processes;

pub use fifo::*;
pub use files::*;
pub use local_socket::*;
pub use processes::*;

/// A control line of the sidecar fixture that ends the program in a way that is neither a success nor the exit by the terminate
/// signal of a stop, and the exit that the host writes for it: the signal SIGHUP (docs/spec/sidecars.md#declaration-and-startup).
pub fn abnormal_stop_exit() -> (&'static str, &'static str) {
    ("signal HUP", "signal 1")
}

/// The null device, which the control text of a fixture names to discard its input.
pub const NULL_DEVICE: &str = "/dev/null";

/// The current local time in the strftime format `format`. The standard library has no local time, so libc formats it.
pub fn local_time(format: &str) -> String {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut parts: libc::tm = unsafe { std::mem::zeroed() };
    assert!(
        !unsafe { libc::localtime_r(&now, &mut parts) }.is_null(),
        "localtime_r: {}",
        std::io::Error::last_os_error()
    );
    let format = CString::new(format).unwrap();
    let mut buffer = [0u8; 64];
    let length = unsafe {
        libc::strftime(
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            format.as_ptr(),
            &parts,
        )
    };
    assert!(length > 0, "strftime wrote nothing");
    String::from_utf8_lossy(&buffer[..length]).into_owned()
}

/// The file of the descriptor fd that this process inherited from its parent.
///
/// # Safety
///
/// fd is open, and nothing else in this process owns it.
pub unsafe fn inherited_file(fd: i32) -> std::fs::File {
    use std::os::fd::FromRawFd;
    unsafe { std::fs::File::from_raw_fd(fd) }
}

/// Makes command start in the existing process group group.
pub fn join_process_group(command: &mut std::process::Command, group: i32) {
    use std::os::unix::process::CommandExt;
    command.process_group(group);
}

/// Sends SIGKILL to the process group group.
pub fn kill_process_group(group: i32) -> std::io::Result<()> {
    if unsafe { libc::kill(-group, libc::SIGKILL) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// The answer of Linux to a signal to a process group whose processes have all ended and whose last member is not reaped yet:
/// success, because Linux delivers a group signal to a zombie of the group; ESRCH comes only after its last member was reaped.
pub fn ended_group_signal_answer() -> Result<(), std::io::ErrorKind> {
    Ok(())
}

/// Raises SIGTERM in this process, the termination signal of the system.
pub fn raise_termination() -> std::io::Result<()> {
    if unsafe { libc::raise(libc::SIGTERM) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// The number of the signal that the quit receives for raise_termination: SIGTERM.
pub const TERMINATION_SIGNAL: i32 = libc::SIGTERM;

/// The sender that the quit names for raise_termination in the process pid: the process itself, which the signal names.
pub fn termination_sender(pid: u32) -> Option<u32> {
    Some(pid)
}

/// Whether an ended process ended by SIGTERM.
pub fn ended_by_termination(status: ExitStatus) -> bool {
    status.signal() == Some(libc::SIGTERM)
}

/// The start of the error of a footprint reading of the process pid that does not exist: Linux reads the footprint from
/// /proc/<pid>/status first, and a pid without a process has no such file.
pub fn footprint_failure_prefix(pid: u32) -> String {
    format!("read /proc/{pid}/status: ")
}

/// Judges the answer of the platform for the folder of the crash reports against the core dump pattern of the kernel
/// (core(5)). A pattern that starts with '|' pipes the dumps to a handler: systemd-coredump keeps them in
/// /var/lib/systemd/coredump and apport in /var/crash, and another handler has no known folder. Another pattern names a file
/// whose folder is absolute or relative to the working folder of the crashed process, which is the working folder of this
/// process; a folder that a specifier names is not one folder, and the platform refuses it.
pub fn judge_crash_reports_folder(answer: Result<std::path::PathBuf, String>) {
    let pattern = std::fs::read_to_string("/proc/sys/kernel/core_pattern").unwrap();
    let pattern = pattern.trim_end();
    let expected = if let Some(command) = pattern.strip_prefix('|') {
        let program = command.split([' ', '\t']).next().unwrap();
        match Path::new(program)
            .file_name()
            .and_then(|name| name.to_str())
        {
            Some("systemd-coredump") => Some(std::path::PathBuf::from("/var/lib/systemd/coredump")),
            Some("apport") => Some(std::path::PathBuf::from("/var/crash")),
            _ => None,
        }
    } else {
        let folder = Path::new(pattern).parent().unwrap();
        if folder.to_str().unwrap().contains('%') {
            None
        } else {
            Some(std::env::current_dir().unwrap().join(folder))
        }
    };
    match expected {
        Some(folder) => assert_eq!(answer, Ok(folder), "core dump pattern {pattern:?}"),
        None => {
            let error = answer.unwrap_err();
            assert!(error.contains(pattern), "{error}");
        }
    }
}

/// Makes command start as it is: the termination that a child raises reaches only that child on this system.
pub fn own_termination_group(_command: &mut std::process::Command) {}

/// Gives a live process of another user than the effective user of the test. A test that root does not run takes process 1,
/// the first process of the system, which root runs, and gets no child; a test that root runs starts `sleep` as the user
/// nobody (65534) and gets the child, which the test ends.
pub fn process_of_another_user() -> std::io::Result<(u32, Option<std::process::Child>)> {
    use std::os::unix::process::CommandExt;
    // SAFETY: geteuid reads the effective user of this process.
    if unsafe { libc::geteuid() } != 0 {
        return Ok((1, None));
    }
    let child = std::process::Command::new("sleep")
        .arg("30")
        .uid(65534)
        .gid(65534)
        .spawn()?;
    Ok((child.id(), Some(child)))
}

/// The reason of a failed open of a missing file, as the file errors of the host write it: the text of ENOENT.
pub const MISSING_FILE_REASON: &str = "no such file or directory";
