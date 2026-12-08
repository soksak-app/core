use super::*;

use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use crate::platform::{GroupProcess, ProgramInput, ProgramStart, StartedProgram};
use std::time::Duration;

/// The variable that makes this test binary a process of a test group: `leader` starts a `member`, prints its process id and
/// waits, and `member` prints that it runs and waits.
const ROLE: &str = "SOKSAK_TEST_GROUP_CHILD";
/// The name of the test that is the body of a process of a test group.
const CHILD_TEST: &str = "platform::windows::child_process::tests::group_child";

/// A command of this test binary that runs only the body of a process of a test group in role.
fn group_child_command(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([CHILD_TEST, "--exact", "--nocapture", "--quiet"])
        .env(ROLE, role)
        .stdout(Stdio::piped());
    command
}

/// Starts the program at path with args, the environment of this process and the variables extra as the leader of a new group,
/// with its standard input on the null device.
fn start_in_group(path: &std::path::Path, args: &[&str], extra: &[(&str, &str)]) -> StartedProgram {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut environment: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    environment.extend(
        extra
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value))),
    );
    start_process_group(ProgramStart {
        path,
        name: path.as_os_str(),
        args: &args,
        directory: None,
        environment: &environment,
        input: ProgramInput::Null,
    })
    .unwrap()
}

/// Starts this test binary as the leader of a new group that runs only the body of a process of a test group in role.
fn start_group_child(role: &str) -> StartedProgram {
    start_in_group(
        &std::env::current_exe().unwrap(),
        &[CHILD_TEST, "--exact", "--nocapture", "--quiet"],
        &[(ROLE, role)],
    )
}

/// The first line of output that starts with prefix, without the prefix. A thread reads the rest of the output, so a later
/// write of the process does not fail on a closed pipe.
fn line_with(output: impl Read + Send + 'static, prefix: &str) -> String {
    let mut lines = BufReader::new(output).lines();
    for line in lines.by_ref() {
        let line = line.unwrap();
        if let Some(rest) = line.strip_prefix(prefix) {
            std::thread::spawn(move || lines.for_each(drop));
            return rest.to_string();
        }
    }
    panic!("the output ended without a line {prefix}");
}

/// The body of a process of a test group; it does nothing in a test run.
// contract: platform.windows.process-group.job-holds-the-processes-of-the-leader
#[test]
fn group_child() {
    // default: a test run has no role variable, and the body does nothing in it.
    let role = std::env::var(ROLE).unwrap_or_default();
    match role.as_str() {
        "leader" => {
            let mut member = group_child_command("member").spawn().unwrap();
            line_with(member.stdout.take().unwrap(), "running");
            println!("pid {}", member.id());
            std::thread::sleep(Duration::from_secs(3600));
            member.wait().unwrap();
        }
        "host" => {
            // A host starts a member as the leader of a new group and ends at once, before it does anything else with the
            // process.
            let member = start_group_child("member");
            println!("pid {}", member.process.id());
            std::process::exit(0);
        }
        "member" => {
            println!("running");
            std::thread::sleep(Duration::from_secs(3600));
        }
        // A test run has no role, and the body does nothing in it.
        _ => {}
    }
}

/// Starts a leader of a new group and returns it and the process id of the member that it started.
fn start_group() -> (GroupProcess, u32) {
    let leader = start_group_child("leader");
    let member = line_with(leader.stdout, "pid ").parse().unwrap();
    (leader.process, member)
}

/// The file of cmd.exe.
fn cmd() -> std::path::PathBuf {
    std::path::Path::new(&std::env::var_os("SystemRoot").expect("SystemRoot is set"))
        .join("System32")
        .join("cmd.exe")
}

/// Whether the process pid ends within the wait; a process that no longer exists has ended.
fn ends_within(pid: u32, wait: Duration) -> bool {
    // SAFETY: the call opens the process by its id.
    let process = match unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) } {
        Ok(process) => process,
        Err(error) if error.code() == ERROR_INVALID_PARAMETER.to_hresult() => return true,
        Err(error) => panic!("open process {pid}: {error}"),
    };
    // SAFETY: the process is open with the right to wait for it.
    let event = unsafe { WaitForSingleObject(process, wait.as_millis() as u32) };
    close(process).unwrap();
    event == WAIT_OBJECT_0
}

// A host that ends right after it started a group, before it did anything else with the process, leaves no process of the
// group: the process is in its job from its creation, and the end of the host closes the job.
// contract: platform.windows.process-group.host-end-ends-the-group
#[test]
fn a_host_that_ends_right_after_a_group_start_leaves_no_process() {
    let mut host = group_child_command("host").spawn().unwrap();
    let member: u32 = line_with(host.stdout.take().unwrap(), "pid ")
        .parse()
        .unwrap();
    assert!(host.wait().unwrap().success());
    if !ends_within(member, Duration::from_secs(10)) {
        // SAFETY: the call opens the process by its id.
        if let Ok(process) = unsafe { OpenProcess(PROCESS_TERMINATE, false, member) } {
            // SAFETY: the process is open with the right to end it.
            let _ended = unsafe { TerminateProcess(process, 1) };
            close(process).unwrap();
        }
        panic!("the member {member} of the group runs after its host ended");
    }
}

// contract: platform.windows.process-group.job-holds-the-processes-of-the-leader
#[test]
fn a_new_process_group_holds_the_child_and_the_processes_that_it_starts() {
    let (mut leader, member) = start_group();
    let members = group_processes(leader.id()).unwrap();
    assert!(
        members.contains(&leader.id()) && members.contains(&member),
        "the job holds {members:?}, want the leader {} and its member {member}",
        leader.id()
    );
    end_process_group(leader.id()).unwrap();
    assert!(!leader.wait().unwrap().success());
}

// contract: platform.windows.process-group.termination-ends-the-group
#[test]
fn terminating_a_process_group_ends_the_leader_and_its_children() {
    let (mut leader, member) = start_group();
    terminate_process_group(leader.id()).unwrap();
    assert!(
        ends_within(leader.id(), Duration::from_secs(10)),
        "the leader runs"
    );
    assert!(
        ends_within(member, Duration::from_secs(10)),
        "the member {member} runs"
    );
    assert!(!leader.wait().unwrap().success());
    end_process_group(leader.id()).unwrap();
}

// contract: platform.windows.process-group.termination-ends-the-group
#[test]
fn terminating_a_group_that_cannot_be_asked_ends_it() {
    // A process that leads a session has no console and no window, so nothing can ask it to end.
    let mut command = group_child_command("member");
    super::super::endpoint::new_session(&mut command).unwrap();
    let mut leader = command.spawn().unwrap();
    terminate_process_group(leader.id()).unwrap();
    assert!(
        ends_within(leader.id(), Duration::from_secs(10)),
        "the leader runs"
    );
    let status = leader.wait().unwrap();
    assert_eq!(
        status.code().map(|code| code as u32),
        Some(STATUS_CONTROL_C_EXIT),
        "the exit of the end of the termination"
    );
    assert!(
        exited_by_termination(status),
        "the exit of the end of the termination is not the exit by the termination"
    );
}

// An exit with another code than STATUS_CONTROL_C_EXIT, such as the code 1 of a force-kill, is no exit by the termination.
// contract: platform.windows.process-group.termination-ends-the-group
#[test]
fn an_exit_with_another_code_is_no_exit_by_the_termination() {
    let status = Command::new("cmd.exe")
        .args(["/c", "exit 1"])
        .status()
        .unwrap();
    assert!(
        !exited_by_termination(status),
        "the exit code 1 is the exit by the termination"
    );
}

// contract: platform.windows.process-group.end-ends-every-process
#[test]
fn ending_a_process_group_kills_the_leader_and_its_children() {
    let (mut leader, member) = start_group();
    end_process_group(leader.id()).unwrap();
    assert_eq!(leader.wait().unwrap().code(), Some(1));
    assert!(
        ends_within(member, Duration::from_secs(10)),
        "the member {member} runs"
    );
}

// contract: platform.windows.process-group.end-ends-every-process
#[test]
fn a_group_without_a_running_process_has_ended() {
    let mut leader = start_in_group(&cmd(), &["/c", "exit 0"], &[]).process;
    let pid = leader.id();
    wait_process_exit(pid).unwrap();
    terminate_process_group(pid).unwrap();
    end_process_group(pid).unwrap();
    assert!(leader.wait().unwrap().success());
}

// A group of Windows is a job object, whose processes leave no zombie: the end and the termination of a group whose processes
// have all ended, also after its leader was reaped, are no error.
// contract: sidecars.end.a-group-of-ended-processes-has-ended
#[test]
fn the_end_of_a_group_whose_leader_was_reaped_is_no_error() {
    let mut leader = start_in_group(&cmd(), &["/c", "exit 0"], &[]).process;
    let pid = leader.id();
    assert!(leader.wait().unwrap().success());
    assert_eq!(end_process_group(pid), Ok(()), "end");
    assert_eq!(terminate_process_group(pid), Ok(()), "terminate");
}

// contract: platform.windows.process-group.wait-leaves-the-exit-to-its-owner
#[test]
fn waiting_for_the_exit_of_a_child_leaves_it_to_its_owner() {
    let mut child = Command::new("cmd.exe")
        .args(["/c", "exit 7"])
        .spawn()
        .unwrap();
    wait_process_exit(child.id()).unwrap();
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(7));
    assert_eq!(
        super::super::endpoint::exit_status(status).unwrap(),
        "exit status 7"
    );
}

// contract: platform.windows.process-group.output-end-ends-the-reads, platform.process.output-end-ends-the-reads
#[test]
fn the_end_of_an_output_ends_its_reads_while_another_process_holds_the_pipe() {
    // The leader writes a line and waits for ping, which it started and which inherited the pipe; the read takes the line, and
    // the end of the output ends the next read although the leader and ping hold the pipe open.
    let StartedProgram {
        process: mut leader,
        stdout: mut reads,
        end_outputs: end,
        ..
    } = start_in_group(
        &cmd(),
        &["/c", "echo first& ping -n 60 127.0.0.1 >nul"],
        &[],
    );
    let mut first = [0u8; 5];
    reads.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"first");
    let (sender, receiver) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut rest = Vec::new();
        sender
            .send(reads.read_to_end(&mut rest).map(|_| rest))
            .unwrap();
    });
    std::thread::sleep(Duration::from_millis(200));
    end();
    let rest = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("the end ended the read")
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&rest).trim(), "");
    reader.join().unwrap();
    end_process_group(leader.id()).unwrap();
    leader.wait().unwrap();
}

// contract: platform.windows.process-group.session-leader-is-detached
#[test]
fn a_new_session_starts_detached_in_a_group_of_its_own() {
    // The leader of a session has no console, so the console of the host lists no such process.
    let mut command = Command::new("cmd.exe");
    command.args(["/c", "ping -n 3 127.0.0.1 >nul"]);
    super::super::endpoint::new_session(&mut command).unwrap();
    let mut leader = command.spawn().unwrap();
    assert!(!console_processes().contains(&leader.id()));
    leader.kill().unwrap();
    leader.wait().unwrap();
}

// contract: program.run.first-argument-is-the-declared-name
#[test]
fn the_command_line_quotes_an_argument_as_the_c_runtime_reads_it() {
    let args = |values: &[&str]| values.iter().map(OsString::from).collect::<Vec<_>>();
    let command_line = |name: &str, args: &[OsString]| {
        String::from_utf16(&command_line(std::ffi::OsStr::new(name), args)).unwrap()
    };
    assert_eq!(
        command_line("plugin:bin/tool", &args(&["a", "b c"])),
        r#"plugin:bin/tool a "b c""#
    );
    assert_eq!(
        command_line("tool", &args(&["", r#"say "hi""#, r"C:\dir\"])),
        r#"tool "" "say \"hi\"" C:\dir\"#
    );
    assert_eq!(
        command_line("tool", &args(&[r"a\b c\"])),
        r#"tool "a\b c\\""#
    );
    assert_eq!(command_line("my tool", &[]), r#""my tool""#);
}

// contract: program.run.first-argument-is-the-declared-name, platform.process.started-program-receives-its-name
#[test]
fn a_declared_program_receives_its_declared_name_as_its_first_argument() {
    use std::io::Read;
    let system = std::env::var_os("SystemRoot").expect("SystemRoot is set");
    let program = std::path::Path::new(&system)
        .join("System32")
        .join("cmd.exe");
    let directory = std::env::temp_dir();
    let environment = vec![
        (std::ffi::OsString::from("SystemRoot"), system.clone()),
        (
            std::ffi::OsString::from("SOKSAK_TEST_MARK"),
            std::ffi::OsString::from("marked"),
        ),
    ];
    // cmd.exe prints the command line that it received in CMDCMDLINE, whose first argument is the name the program sees.
    let args = vec![
        OsString::from("/d"),
        OsString::from("/c"),
        OsString::from("echo %CMDCMDLINE%& echo %SOKSAK_TEST_MARK%& exit 3"),
    ];
    let started = start_process_group(ProgramStart {
        path: &program,
        name: std::ffi::OsStr::new("plugin:bin/declared"),
        args: &args,
        directory: Some(&directory),
        environment: &environment,
        input: ProgramInput::Null,
    })
    .expect("start");
    let StartedProgram {
        mut process,
        mut stdout,
        mut stderr,
        ..
    } = started;
    let id = process.id();
    let mut output = String::new();
    stdout.read_to_string(&mut output).expect("stdout");
    let mut errors = String::new();
    stderr.read_to_string(&mut errors).expect("stderr");
    let status = process.wait().expect("wait");
    assert!(id > 0);
    assert_eq!(
        status.code(),
        Some(3),
        "output {output:?}, errors {errors:?}"
    );
    let mut lines = output.lines();
    let first = lines.next().expect("the command line");
    assert!(
        first.starts_with("plugin:bin/declared /d /c "),
        "the first argument of {first:?} is not the declared name"
    );
    assert_eq!(lines.next().map(str::trim_end), Some("marked"));
    end_process_group(id).expect("the group of an ended program ends");
}

// An end of the reads of an output that the system refuses, here an end whose handle is a file and no event, is a failure of the
// sidecar output in the records of the native layer.
// contract: platform.windows.child-process.refused-output-end-is-recorded
#[test]
fn a_refused_end_of_an_output_is_recorded_as_an_error() {
    let file = std::fs::File::open(std::env::current_exe().expect("the test program"))
        .expect("the test program is opened");
    let end = ExitEnd {
        end: std::sync::Arc::new(OwnedHandle::from(file)),
    };
    let from = crate::event_record::buffered_events().len();
    end.end();
    let records: Vec<String> = crate::event_record::buffered_events()[from..]
        .iter()
        .filter(|(_, fields)| {
            fields["where"] == "sidecar output"
                && fields["text"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("output end: "))
        })
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(records, ["native.record.error"]);
}
