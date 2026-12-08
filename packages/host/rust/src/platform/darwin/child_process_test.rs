use std::io::Read;

use super::super::{Platform, ProgramInput, ProgramStart};
use super::Darwin;
use super::child_process::{
    exit_signal, group_signal_result, process_group_id, set_program_name, signal_name,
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

/// Kills the process group of a test when the test ends, so a process that a test leaves running ends with it.
struct GroupGuard(i32);

impl Drop for GroupGuard {
    fn drop(&mut self) {
        // SAFETY: the call only sends a signal to a process group.
        if unsafe { libc::killpg(self.0, libc::SIGKILL) } != 0 {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                eprintln!("kill the process group {}: {error}", self.0);
            }
        }
    }
}

// The end of an output ends its reads with what the pipe holds, although a process that the child started keeps the
// write end open (docs/spec/sidecars.md#declaration-and-startup).
// contract: platform.process.output-end-ends-the-reads
#[test]
fn the_end_of_an_output_ends_its_reads_while_another_process_holds_the_pipe() {
    let mut leader = Darwin
        .start_process_group(ProgramStart {
            path: std::path::Path::new("/bin/sh"),
            name: std::ffi::OsStr::new("/bin/sh"),
            args: &["-c".into(), "printf start; sleep 30 &".into()],
            directory: None,
            environment: &std::env::vars_os().collect::<Vec<_>>(),
            input: ProgramInput::Null,
        })
        .unwrap();
    let _guard = GroupGuard(leader.process.id() as i32);
    assert!(leader.process.wait().unwrap().success());
    (leader.end_outputs)();
    let mut output = String::new();
    leader.stdout.read_to_string(&mut output).unwrap();
    assert_eq!(output, "start");
}

// A process that a signal ended is named by the SIG name of that signal by its number on macOS, where SIGBUS is 10, SIGSYS is 12,
// SIGUSR1 is 30 and SIGUSR2 is 31, numbers that Linux gives to other signals (docs/spec/native-surfaces.md#program-runs).
// contract: program.run.signal-is-named-by-its-number-on-the-system
#[test]
fn a_signal_that_ends_a_process_is_named_by_its_number_on_macos() {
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
        assert_eq!(exit_signal(status), Some(signal), "{status}");
        assert_eq!(signal_name(signal), name, "the signal {signal}");
    }
}
