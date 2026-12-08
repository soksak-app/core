use std::io::{BufRead, BufReader, Read};
use std::os::fd::{AsRawFd, FromRawFd};

use super::super::{Platform, ProgramInput, ProgramStart, StartedProgram};
use super::Linux;
use super::child_process::{
    exit_signal, group_signal_result, process_group_id, running_group_processes, set_program_name,
    signal_name,
};

// The system refuses a signal to a process group with an error other than ESRCH or EPERM, or the read of the processes of
// the group fails, only for an input that the host does not make; the test hands the judgement of the signal answer those
// errors, and both hosts name the system error with its number (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.end.names-the-system-error-by-its-number
#[test]
fn a_refused_group_signal_names_the_system_error_by_its_number() {
    let answer = Err(std::io::Error::from_raw_os_error(libc::EINVAL));
    assert_eq!(
        group_signal_result(answer, || panic!("an EINVAL answer reads no process")),
        Err("errno 22".to_string()),
        "signal"
    );
    let answer = Err(std::io::Error::from_raw_os_error(libc::EPERM));
    assert_eq!(
        group_signal_result(answer, || Err(std::io::Error::from_raw_os_error(
            libc::ENOMEM
        ))),
        Err("read the processes of the group: errno 12".to_string()),
        "read"
    );
    let answer = Err(std::io::Error::from_raw_os_error(libc::EPERM));
    assert_eq!(
        group_signal_result(answer, || Ok(vec![7, 8])),
        Err("operation not permitted; running: pid 7, pid 8".to_string()),
        "running"
    );
}

// A process group id is a positive signed 32-bit number: the system reads the negated id of a group signal as 32 bits, so 0
// would signal the group of the host, and an id that wraps to 0 or 1 would signal the group of the host or every process.
// The test hands the conversion those ids without sending a signal (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.end.refuses-a-group-id-out-of-range
#[test]
fn a_process_group_id_out_of_range_is_refused() {
    for pid in [0, 1 << 31, u32::MAX] {
        assert_eq!(
            process_group_id(pid),
            Err("out of range".to_string()),
            "{pid}"
        );
    }
    assert_eq!(process_group_id(1), Ok(1));
    assert_eq!(process_group_id(i32::MAX as u32), Ok(i32::MAX));
}

// The processes of a group that run are its members that are neither zombies nor dead, read from the process table: a
// leader that runs is one, and the same leader as a zombie is none.
// contract: platform.linux.running-group-processes-leave-out-zombies
#[test]
fn the_running_processes_of_a_group_leave_out_its_zombies() {
    let (mut leader, _guard) = start_group("echo started; exec sleep 30");
    let pid = leader.process.id() as i32;
    read_first_line(&mut leader);
    assert_eq!(running_group_processes(pid).unwrap(), vec![pid], "running");
    assert_eq!(Linux.end_process_group(pid as u32), Ok(()));
    assert_eq!(Linux.wait_process_exit(pid as u32), Ok(()));
    assert_eq!(
        running_group_processes(pid).unwrap(),
        Vec::<i32>::new(),
        "zombie"
    );
    assert_eq!(
        exit_signal(leader.process.wait().unwrap()),
        Some(libc::SIGKILL)
    );
}

// A program that the host starts receives the declared name as its first argument, the name by which it knows itself.
// contract: platform.process.started-program-receives-its-name
#[test]
fn a_started_program_receives_its_name_as_its_first_argument() {
    let mut command = std::process::Command::new("/bin/sh");
    set_program_name(&mut command, "declared-name");
    let output = command.args(["-c", "printf %s \"$0\""]).output().unwrap();
    assert!(output.status.success(), "sh: {output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "declared-name");
}

// The exit signal names the signal that ended a process, and is None for a process that exited with a code.
// contract: platform.process.exit-signal-names-the-signal
#[test]
fn the_exit_signal_names_the_signal_that_ended_a_process() {
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "read line"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    assert_eq!(unsafe { libc::kill(child.id() as i32, libc::SIGTERM) }, 0);
    let status = child.wait().unwrap();
    assert_eq!(exit_signal(status), Some(libc::SIGTERM));
    let status = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 3"])
        .status()
        .unwrap();
    assert_eq!(exit_signal(status), None);
}

/// Kills the process group of a test at its end, so a failed test leaves no process of its group behind.
struct GroupGuard(i32);

impl Drop for GroupGuard {
    fn drop(&mut self) {
        if unsafe { libc::killpg(self.0, libc::SIGKILL) } != 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                eprintln!("kill the process group {}: {error}", self.0);
            }
        }
    }
}

/// Whether the process `pid` ends within `milliseconds`, read from a pidfd of the process; a process that no longer
/// exists has ended.
fn ends_within(pid: i32, milliseconds: i32) -> bool {
    let descriptor = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if descriptor < 0 {
        let error = std::io::Error::last_os_error();
        assert_eq!(
            error.raw_os_error(),
            Some(libc::ESRCH),
            "pidfd_open {pid}: {error}"
        );
        return true;
    }
    let descriptor = unsafe { std::os::fd::OwnedFd::from_raw_fd(descriptor as i32) };
    let mut watch = libc::pollfd {
        fd: descriptor.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let ready = unsafe { libc::poll(&mut watch, 1, milliseconds) };
    assert!(ready >= 0, "poll: {}", std::io::Error::last_os_error());
    ready == 1
}

/// Starts `script` with /bin/sh as the leader of a new process group, with its standard output piped.
fn start_group(script: &str) -> (StartedProgram, GroupGuard) {
    let child = Linux
        .start_process_group(ProgramStart {
            path: std::path::Path::new("/bin/sh"),
            name: std::ffi::OsStr::new("/bin/sh"),
            args: &["-c".into(), script.into()],
            directory: None,
            environment: &std::env::vars_os().collect::<Vec<_>>(),
            input: ProgramInput::Null,
        })
        .unwrap();
    let guard = GroupGuard(child.process.id() as i32);
    (child, guard)
}

/// Reads the first line that the leader writes.
fn read_first_line(leader: &mut StartedProgram) -> String {
    let mut line = String::new();
    BufReader::new(&mut leader.stdout)
        .read_line(&mut line)
        .unwrap();
    line.trim().to_string()
}

/// Reads the pid that the leader writes as its first line: the pid of a process that it started in its group.
fn read_child_pid(leader: &mut StartedProgram) -> i32 {
    read_first_line(leader).parse().unwrap()
}

// A child that the host starts in a new process group leads that group, and the processes that it starts belong to it
// (docs/spec/sidecars.md#declaration-and-startup).
// contract: platform.linux.process-group-holds-the-child-and-its-processes
#[test]
fn a_new_process_group_holds_the_child_and_the_processes_that_it_starts() {
    let (mut leader, _guard) = start_group("sleep 30 & echo $!; wait");
    let pid = leader.process.id() as i32;
    let child = read_child_pid(&mut leader);
    assert_eq!(unsafe { libc::getpgid(pid) }, pid, "group of the leader");
    assert_eq!(unsafe { libc::getpgid(child) }, pid, "group of its child");
    assert_eq!(Linux.end_process_group(pid as u32), Ok(()));
    leader.process.wait().unwrap();
}

// The terminate signal to a process group ends the leader by SIGTERM and the processes that it started, the stop of a
// sidecar (docs/spec/sidecars.md#declaration-and-startup).
// contract: platform.linux.process-group-terminate-ends-the-leader-and-its-children
#[test]
fn terminating_a_process_group_ends_the_leader_and_its_children() {
    let (mut leader, _guard) = start_group("sleep 30 & echo $!; wait");
    let child = read_child_pid(&mut leader);
    assert_eq!(Linux.terminate_process_group(leader.process.id()), Ok(()));
    let status = leader.process.wait().unwrap();
    assert!(Linux.exited_by_termination(status), "leader: {status:?}");
    assert!(
        ends_within(child, 10_000),
        "the child {child} of the leader runs"
    );
}

// The force-kill signal to a process group ends the leader by SIGKILL and the processes that it started.
// contract: platform.linux.process-group-end-kills-the-leader-and-its-children
#[test]
fn ending_a_process_group_kills_the_leader_and_its_children() {
    let (mut leader, _guard) = start_group("sleep 30 & echo $!; wait");
    let child = read_child_pid(&mut leader);
    assert_eq!(Linux.end_process_group(leader.process.id()), Ok(()));
    let status = leader.process.wait().unwrap();
    assert_eq!(
        exit_signal(status),
        Some(libc::SIGKILL),
        "leader: {status:?}"
    );
    assert!(
        ends_within(child, 10_000),
        "the child {child} of the leader runs"
    );
}

// A group whose processes have all ended has ended, whether its leader is a zombie or was reaped: both signals answer
// success.
// contract: sidecars.end.a-group-of-ended-processes-has-ended
#[test]
fn a_group_without_a_running_process_has_ended() {
    let (mut leader, _guard) = start_group("exit 0");
    let pid = leader.process.id();
    assert_eq!(Linux.wait_process_exit(pid), Ok(()), "wait");
    assert_eq!(Linux.end_process_group(pid), Ok(()), "end, zombie leader");
    assert_eq!(
        Linux.terminate_process_group(pid),
        Ok(()),
        "terminate, zombie leader"
    );
    assert!(leader.process.wait().unwrap().success());
    assert_eq!(Linux.end_process_group(pid), Ok(()), "end, reaped group");
    assert_eq!(
        Linux.terminate_process_group(pid),
        Ok(()),
        "terminate, reaped group"
    );
}

// The wait for the exit of a child does not reap it, so its owner still reads its status; a child that another wait
// reaped has exited too.
// contract: platform.linux.exit-wait-leaves-the-child-to-its-owner
#[test]
fn waiting_for_the_exit_of_a_child_leaves_it_to_its_owner() {
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 7"])
        .spawn()
        .unwrap();
    assert_eq!(Linux.wait_process_exit(child.id()), Ok(()), "exit");
    assert_eq!(child.wait().unwrap().code(), Some(7));
    assert_eq!(Linux.wait_process_exit(child.id()), Ok(()), "reaped");
}

// The end of an output ends its reads with what the pipe holds, although a process that the child started keeps the
// write end open (docs/spec/sidecars.md#declaration-and-startup).
// contract: platform.process.output-end-ends-the-reads
#[test]
fn the_end_of_an_output_ends_its_reads_while_another_process_holds_the_pipe() {
    let (mut leader, _guard) = start_group("printf start; sleep 30 &");
    assert!(leader.process.wait().unwrap().success());
    (leader.end_outputs)();
    let mut output = String::new();
    leader.stdout.read_to_string(&mut output).unwrap();
    assert_eq!(output, "start");
}

// A process that a signal ended is named by the SIG name of that signal by its number on Linux, where SIGUSR1 is 10, SIGUSR2 is 12,
// SIGBUS is 7 and SIGSYS is 31, numbers that macOS gives to other signals (docs/spec/native-surfaces.md#program-runs).
// contract: program.run.signal-is-named-by-its-number-on-the-system
#[test]
fn a_signal_that_ends_a_process_is_named_by_its_number_on_linux() {
    for (signal, name) in [
        (libc::SIGUSR1, "SIGUSR1"),
        (libc::SIGUSR2, "SIGUSR2"),
        (libc::SIGBUS, "SIGBUS"),
        (libc::SIGSYS, "SIGSYS"),
    ] {
        let status = std::process::Command::new("/bin/sh")
            .args(["-c", &format!("kill -{signal} $$")])
            .status()
            .unwrap();
        let ended = exit_signal(status);
        assert_eq!(ended, Some(signal), "{status}");
        assert_eq!(signal_name(signal), name, "the signal {signal}");
    }
}
