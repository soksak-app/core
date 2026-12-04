//! The process group, the program name, the exit and the output pipes of a child process that the host starts as a sidecar
//! (docs/spec/sidecars.md#declaration-and-startup), through the Unix extensions of the standard library and the system calls
//! of Linux.

use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::Arc;

/// The declared path itself: macOS and Linux start an executable by its name without an extension
/// (docs/spec/sidecars.md#executable-file).
pub fn program_file(declared: &std::path::Path) -> std::path::PathBuf {
    declared.to_path_buf()
}

/// Makes command the leader of a new process group.
pub fn new_process_group(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

/// Sends SIGKILL to the process group pid; ESRCH, or EPERM while no process of the group runs, means that the group has
/// ended (signal_process_group).
pub fn end_process_group(pid: u32) -> Result<(), String> {
    signal_process_group(pid, libc::SIGKILL)
        .map_err(|error| format!("end process group {pid}: {error}"))
}

/// Sends SIGTERM to the process group pid; ESRCH, or EPERM while no process of the group runs, means that the group has
/// ended (signal_process_group).
pub fn terminate_process_group(pid: u32) -> Result<(), String> {
    signal_process_group(pid, libc::SIGTERM)
        .map_err(|error| format!("terminate process group {pid}: {error}"))
}

/// Sends `signal` to the process group `pid`. Linux answers ESRCH when the group has no process, which is so once its last
/// process was reaped, and signals a zombie of the group with success. It answers EPERM when it signalled no process of the
/// group because the host may signal none of them; a zombie of another user is such a process. The refusal is therefore
/// judged by the states of the processes of the group: EPERM while none of them runs is the end of the group, as ESRCH is;
/// EPERM while one runs is an error that names the processes that run.
fn signal_process_group(pid: u32, signal: i32) -> Result<(), String> {
    let group = process_group_id(pid)?;
    // SAFETY: killpg only sends a signal to the group, whose id is positive.
    let answer = if unsafe { libc::killpg(group, signal) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    };
    group_signal_result(answer, || running_group_processes(group))
}

/// The id of the process group of the leader `pid` as the system takes it: a positive signed 32-bit number, because the
/// system signals the group of the caller for 0.
pub(super) fn process_group_id(pid: u32) -> Result<i32, String> {
    match i32::try_from(pid) {
        Ok(group) if group > 0 => Ok(group),
        _ => Err("out of range".to_string()),
    }
}

/// Judges the answer of a signal to a process group (signal_process_group); `running` reads the processes of the group
/// that run.
pub(super) fn group_signal_result(
    answer: std::io::Result<()>,
    running: impl FnOnce() -> std::io::Result<Vec<i32>>,
) -> Result<(), String> {
    let Err(error) = answer else {
        return Ok(());
    };
    match error.raw_os_error() {
        Some(libc::ESRCH) => Ok(()),
        Some(libc::EPERM) => {
            let running = running().map_err(|error| {
                format!("read the processes of the group: {}", system_error(&error))
            })?;
            if running.is_empty() {
                return Ok(());
            }
            let running: Vec<String> = running.iter().map(|pid| format!("pid {pid}")).collect();
            Err(format!(
                "operation not permitted; running: {}",
                running.join(", ")
            ))
        }
        _ => Err(system_error(&error)),
    }
}

/// Names a system error by its number, `errno <n>`, the form of the system error text of both hosts; an error without a
/// number keeps its text.
fn system_error(error: &std::io::Error) -> String {
    match error.raw_os_error() {
        Some(errno) => format!("errno {errno}"),
        None => error.to_string(),
    }
}

/// The processes of the group `group` that run, from the process table of the kernel: the processes of `/proc` whose fifth
/// field of `/proc/<pid>/stat`, the process group, is `group` and whose third field, the state, is neither a zombie (Z) nor
/// dead (X) (proc(5)).
pub(super) fn running_group_processes(group: i32) -> std::io::Result<Vec<i32>> {
    let invalid = |text: String| std::io::Error::new(std::io::ErrorKind::InvalidData, text);
    let mut running = Vec::new();
    for entry in std::fs::read_dir("/proc")? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            // silent: a name that is no number names no process, because /proc also holds the files of the system.
            .and_then(|name| name.parse::<i32>().ok())
        else {
            continue;
        };
        let path = format!("/proc/{pid}/stat");
        let stat = match std::fs::read_to_string(&path) {
            Ok(stat) => stat,
            // A process that ended after the listing is no member that runs.
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound
                    || error.raw_os_error() == Some(libc::ESRCH) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        };
        // The command name of the second field is in parentheses and may hold spaces and parentheses, so the fields after it
        // start after its last closing parenthesis.
        let (_, rest) = stat
            .rsplit_once(')')
            .ok_or_else(|| invalid(format!("{path} has no command field")))?;
        let fields: Vec<&str> = rest.split_whitespace().collect();
        let (Some(state), Some(member)) = (fields.first(), fields.get(2)) else {
            return Err(invalid(format!("{path} has no field 5")));
        };
        let member: i32 = member
            .parse()
            .map_err(|error| invalid(format!("field 5 of {path}: {error}")))?;
        if member == group && *state != "Z" && *state != "X" {
            running.push(pid);
        }
    }
    Ok(running)
}

/// Makes command start with name as the first argument of its program.
pub fn set_program_name(command: &mut std::process::Command, name: &str) {
    use std::os::unix::process::CommandExt;
    command.arg0(name);
}

/// The signal that ended an ended process, or None when it exited with a code.
pub fn exit_signal(status: std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    status.signal()
}

/// Waits until the child process pid exits, without reaping it, with waitid and WEXITED|WNOWAIT, so its owner still reaps it
/// and reads its status. A child that another wait reaped first has exited too (ECHILD).
pub fn wait_process_exit(pid: u32) -> Result<(), String> {
    let id = libc::id_t::try_from(pid).map_err(|_| format!("process {pid} is out of range"))?;
    loop {
        // SAFETY: a zeroed siginfo_t is a valid value that waitid overwrites.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        // SAFETY: info is a siginfo_t that lives during the call.
        if unsafe { libc::waitid(libc::P_PID, id, &mut info, libc::WEXITED | libc::WNOWAIT) } == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        match error.raw_os_error() {
            Some(libc::EINTR) => continue,
            Some(libc::ECHILD) => return Ok(()),
            _ => return Err(format!("wait for the exit of process {pid}: {error}")),
        }
    }
}

/// An output pipe of a child process whose reads end when its end is called: a read then takes what the pipe holds at that
/// moment and returns the end of the output, although another process keeps the write end open.
pub struct ExitOutput {
    output: OwnedFd,
    wake: Arc<OwnedFd>,
    ended: bool,
}

/// Ends the reads of an `ExitOutput`.
pub struct ExitEnd {
    wake: Arc<OwnedFd>,
}

/// Makes the reads of output end with the end that it returns. The end writes to an eventfd that the reads poll with the
/// output.
pub fn exit_output(output: OwnedFd) -> Result<(ExitOutput, ExitEnd), String> {
    // A sidecar that starts later does not inherit the eventfd, and a write never waits.
    // SAFETY: eventfd only creates a descriptor.
    let descriptor = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if descriptor < 0 {
        return Err(format!(
            "output end eventfd: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: the eventfd is a new descriptor that nothing else owns.
    let wake = Arc::new(unsafe { OwnedFd::from_raw_fd(descriptor) });
    Ok((
        ExitOutput {
            output,
            wake: Arc::clone(&wake),
            ended: false,
        },
        ExitEnd { wake },
    ))
}

impl ExitEnd {
    /// Ends the reads of the output.
    pub fn end(&self) {
        // The counter of the eventfd overflows only after 2^64 - 2 ends, so a write fails only for an error of the system.
        // SAFETY: the end owns a reference to the eventfd, which stays open during the call.
        if unsafe { libc::eventfd_write(self.wake.as_raw_fd(), 1) } != 0 {
            crate::application_log::log_info(
                "sidecar output",
                format!("output end: {}", std::io::Error::last_os_error()),
            );
        }
    }
}

impl ExitOutput {
    /// Reads what the output holds now, without waiting; an output that holds nothing has ended.
    fn read_available(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            // SAFETY: the output is open, and buffer has the length that the call states.
            let read = unsafe {
                libc::read(
                    self.output.as_raw_fd(),
                    buffer.as_mut_ptr().cast(),
                    buffer.len(),
                )
            };
            if read >= 0 {
                return Ok(read as usize);
            }
            let error = std::io::Error::last_os_error();
            match error.raw_os_error() {
                Some(libc::EINTR) => continue,
                Some(libc::EAGAIN) => return Ok(0),
                _ => return Err(error),
            }
        }
    }
}

impl Read for ExitOutput {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.ended {
                return self.read_available(buffer);
            }
            let mut descriptors = [
                libc::pollfd {
                    fd: self.output.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: self.wake.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            // SAFETY: descriptors holds the two entries that the call states, and both descriptors are open.
            if unsafe { libc::poll(descriptors.as_mut_ptr(), 2, -1) } < 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                return Err(error);
            }
            if descriptors[1].revents != 0 {
                // The exit ended the output: the reads that follow take what it holds without waiting.
                // SAFETY: fcntl reads and sets the status flags of the open output.
                let flags = unsafe { libc::fcntl(self.output.as_raw_fd(), libc::F_GETFL) };
                if flags < 0
                    || unsafe {
                        libc::fcntl(
                            self.output.as_raw_fd(),
                            libc::F_SETFL,
                            flags | libc::O_NONBLOCK,
                        )
                    } < 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                self.ended = true;
                continue;
            }
            if descriptors[0].revents != 0 {
                // The pipe holds bytes or its writers closed it, so the read does not wait.
                // SAFETY: the output is open, and buffer has the length that the call states.
                let read = unsafe {
                    libc::read(
                        self.output.as_raw_fd(),
                        buffer.as_mut_ptr().cast(),
                        buffer.len(),
                    )
                };
                if read >= 0 {
                    return Ok(read as usize);
                }
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                return Err(error);
            }
        }
    }
}

/// Starts a declared program with the declared name as its first argument, in a new process group, with its standard input
/// on the null device and its output in two pipes.
pub fn spawn_program(
    program: super::super::ProgramStart<'_>,
) -> Result<super::super::StartedProgram, String> {
    use std::os::unix::process::CommandExt;
    let mut command = std::process::Command::new(program.path);
    set_program_name(&mut command, program.name);
    let mut child = command
        .args(program.args)
        .current_dir(program.directory)
        .env_clear()
        .envs(program.environment.iter().map(|(key, value)| (key, value)))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|error| error.to_string())?;
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        // A piped stream is always present; a child without one is ended and reaped before the failure returns.
        let ended = child.kill().and_then(|()| child.wait().map(|_| ()));
        return Err(match ended {
            Ok(()) => "the output pipes are missing".to_string(),
            Err(error) => format!("the output pipes are missing; end failed: {error}"),
        });
    };
    Ok(super::super::StartedProgram {
        id: child.id(),
        stdout: Box::new(stdout),
        stderr: Box::new(stderr),
        wait: Box::new(move || child.wait()),
    })
}
