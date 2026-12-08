//! The system calls of the integration tests on macOS that the host library does not offer: directories with a Unix mode,
//! symbolic links, FIFOs, the local socket listener, the signals and sessions of processes and the local time. The tests call
//! these functions instead of the Unix extensions of the standard library and libc, so the tests compile on every system.

use std::ffi::CString;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

/// A control line of the sidecar fixture that ends the program in a way that is neither a success nor the exit by the terminate
/// signal of a stop, and the exit that the host writes for it: the signal SIGHUP (docs/spec/sidecars.md#declaration-and-startup).
pub fn abnormal_stop_exit() -> (&'static str, &'static str) {
    ("signal HUP", "signal 1")
}

/// The null device, which the control text of a fixture names to discard its input.
pub const NULL_DEVICE: &str = "/dev/null";

/// The local socket listener of the tests: a Unix socket.
pub type Listener = std::os::unix::net::UnixListener;

/// The address that a test listens on at path and writes in `endpoint.json`: the path of its socket.
pub fn endpoint_address(path: &Path) -> String {
    path.display().to_string()
}

/// The transport of the endpoint in `endpoint.json` (docs/spec/endpoint.md#transport).
pub const ENDPOINT_TRANSPORT: &str = "unix";

/// Whether the socket of an endpoint exists at address.
pub fn endpoint_address_exists(address: &str) -> bool {
    Path::new(address).exists()
}

/// Binds a listener at path.
pub fn bind_listener(path: &Path) -> std::io::Result<Listener> {
    Listener::bind(path)
}

/// Creates the directory path with the Unix mode mode.
pub fn create_dir_with_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    std::fs::DirBuilder::new().mode(mode).create(path)
}

/// Creates at link a symbolic link that points to target.
pub fn link(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// Makes the FIFO path with the Unix mode mode.
pub fn make_fifo(path: &Path, mode: u32) -> std::io::Result<()> {
    let name = CString::new(path.to_str().unwrap()).unwrap();
    if unsafe { libc::mkfifo(name.as_ptr(), mode as libc::mode_t) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// A FIFO of the tests: a reader that opens its path is held until the writer that `open_writer` gives closes it, `hold` keeps a
/// writer until `close`, `write` writes text to the readers and `read_all` reads what one writer wrote. The Go test platform has
/// the same FIFO (fifo_unix.go).
pub struct Fifo {
    path: PathBuf,
    /// The writer that `hold` opened, which the FIFO keeps until `close`.
    held: Option<std::fs::File>,
}

impl Fifo {
    /// The path that a reader opens.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Opens the writer of the FIFO. The open returns once a reader opened the path.
    pub fn open_writer(self) -> std::io::Result<std::fs::File> {
        std::fs::OpenOptions::new().write(true).open(&self.path)
    }

    /// Opens a writer that the FIFO keeps until `close`: from then on a reader waits for a line or for `close`, and `write`
    /// leaves its text in the FIFO without waiting for a reader. A read-write open does not wait for a reader.
    pub fn hold(&mut self) -> std::io::Result<()> {
        if self.held.is_some() {
            return Err(std::io::Error::other(format!(
                "{}: the FIFO is held",
                self.path.display()
            )));
        }
        self.held = Some(
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.path)?,
        );
        Ok(())
    }

    /// Writes text to the readers of the FIFO. A FIFO that `hold` holds takes the text at once; any other opens a writer, which
    /// waits for a reader, writes the text and closes, as one writer that comes and goes.
    pub fn write(&self, text: &str) -> std::io::Result<()> {
        use std::io::Write;
        match &self.held {
            Some(held) => {
                let mut held: &std::fs::File = held;
                held.write_all(text.as_bytes())
            }
            None => std::fs::OpenOptions::new()
                .write(true)
                .open(&self.path)?
                .write_all(text.as_bytes()),
        }
    }

    /// Opens a reader of the FIFO, which waits for a writer, and reads until that writer closes.
    pub fn read_all(&self) -> std::io::Result<Vec<u8>> {
        std::fs::read(&self.path)
    }

    /// Closes the writer that `hold` opened, which ends the reads of the readers.
    pub fn close(mut self) -> std::io::Result<()> {
        self.held.take();
        Ok(())
    }
}

/// Makes the FIFO name in folder, which only the owner reads and writes.
pub fn fifo(folder: &Path, name: &str) -> std::io::Result<Fifo> {
    let path = folder.join(name);
    make_fifo(&path, 0o600)?;
    Ok(Fifo { path, held: None })
}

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

/// The inode of the file at path, which changes when a write replaces the file.
pub fn file_inode(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .ino()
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

/// The answer of Darwin to a signal to a process group whose processes have all ended and whose last member is not reaped yet:
/// EPERM, because Darwin delivers a group signal to no zombie and the group exists until its last member is reaped.
pub fn ended_group_signal_answer() -> Result<(), std::io::ErrorKind> {
    Err(std::io::ErrorKind::PermissionDenied)
}

/// Raises SIGTERM in this process, the termination signal of the system.
pub fn raise_termination() -> std::io::Result<()> {
    if unsafe { libc::raise(libc::SIGTERM) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Whether an ended process ended by SIGTERM.
pub fn ended_by_termination(status: ExitStatus) -> bool {
    status.signal() == Some(libc::SIGTERM)
}

/// Runs `action` and returns its result. The file permission bits bind each process of Darwin except one of uid 0, which
/// passes them, and Darwin has no capability that a process of uid 0 can remove for an action; so a test that runs as uid 0
/// fails here.
pub fn with_file_permissions<T>(action: impl FnOnce() -> T) -> T {
    assert!(
        unsafe { libc::geteuid() } != 0,
        "a process of uid 0 passes the file permission bits on darwin"
    );
    action()
}

/// The start of the error of a footprint reading of the process pid that does not exist: Darwin reads the footprint through
/// the task name port of the process, and task_name_for_pid refuses a pid without a process.
pub fn footprint_failure_prefix(pid: u32) -> String {
    format!("task_name_for_pid for pid {pid}: kern_return ")
}

/// Judges the answer of the platform for the folder of the crash reports: Darwin writes them to the folder
/// `Library/Logs/DiagnosticReports` of the home folder of the user.
pub fn judge_crash_reports_folder(answer: Result<std::path::PathBuf, String>) {
    let directory = answer.unwrap();
    assert!(directory.is_absolute(), "{directory:?}");
    assert!(
        directory.ends_with("Library/Logs/DiagnosticReports"),
        "{directory:?}"
    );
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
