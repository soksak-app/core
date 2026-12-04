use super::*;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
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
        "member" => {
            println!("running");
            std::thread::sleep(Duration::from_secs(3600));
        }
        // A test run has no role, and the body does nothing in it.
        _ => {}
    }
}

/// Starts a leader of a new group and returns it and the process id of the member that it started.
fn start_group() -> (Child, u32) {
    let mut command = group_child_command("leader");
    new_process_group(&mut command);
    let mut leader = command.spawn().unwrap();
    join_process_group(&leader).unwrap();
    let member = line_with(leader.stdout.take().unwrap(), "pid ")
        .parse()
        .unwrap();
    (leader, member)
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
    assert_eq!(leader.wait().unwrap().code(), Some(1));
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
    let mut command = Command::new("cmd.exe");
    command.args(["/c", "exit 0"]);
    new_process_group(&mut command);
    let mut leader = command.spawn().unwrap();
    join_process_group(&leader).unwrap();
    let pid = leader.id();
    wait_process_exit(pid).unwrap();
    terminate_process_group(pid).unwrap();
    end_process_group(pid).unwrap();
    assert!(leader.wait().unwrap().success());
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

// contract: platform.windows.process-group.output-end-ends-the-reads
#[test]
fn the_end_of_an_output_ends_its_reads_while_another_process_holds_the_pipe() {
    // The leader writes a line and waits; the read takes the line, and the end of the output ends the next read although the
    // leader holds the pipe open.
    let mut command = Command::new("cmd.exe");
    command
        .args(["/c", "echo first& ping -n 60 127.0.0.1 >nul"])
        .stdout(Stdio::piped());
    new_process_group(&mut command);
    let mut leader = command.spawn().unwrap();
    join_process_group(&leader).unwrap();
    let stdout = leader.stdout.take().unwrap();
    let (mut reads, end) = exit_output(OwnedHandle::from(stdout)).unwrap();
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
    end.end();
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
    let args = |values: &[&str]| {
        values
            .iter()
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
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

// contract: program.run.first-argument-is-the-declared-name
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
        "/d".to_string(),
        "/c".to_string(),
        "echo %CMDCMDLINE%& echo %SOKSAK_TEST_MARK%& exit 3".to_string(),
    ];
    let started = spawn_program(crate::platform::ProgramStart {
        path: &program,
        name: "plugin:bin/declared",
        args: &args,
        directory: &directory,
        environment: &environment,
    })
    .expect("start");
    let crate::platform::StartedProgram {
        id,
        mut stdout,
        mut stderr,
        wait,
    } = started;
    let mut output = String::new();
    stdout.read_to_string(&mut output).expect("stdout");
    let mut errors = String::new();
    stderr.read_to_string(&mut errors).expect("stderr");
    let status = wait().expect("wait");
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

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
#[test]
fn a_declared_executable_starts_its_exe_file() {
    let folder = tempfile::tempdir().expect("a test folder");
    std::fs::copy(
        std::env::current_exe().unwrap(),
        folder.path().join("declared.exe"),
    )
    .expect("copy the test program");
    let declared = folder.path().join("declared");
    let file = program_file(&declared);
    assert_eq!(file, folder.path().join("declared.exe"));
    let mut child = Command::new(&file)
        .args([CHILD_TEST, "--exact", "--nocapture", "--quiet"])
        .env(ROLE, "member")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("start {}: {error}", file.display()));
    line_with(child.stdout.take().unwrap(), "running");
    child.kill().expect("end the started program");
    child.wait().expect("wait for the started program");
}

// contract: platform.windows.sidecar.declared-executable-is-its-exe-file
#[test]
fn a_declared_executable_does_not_start_a_batch_file_of_its_name() {
    let folder = tempfile::tempdir().expect("a test folder");
    std::fs::write(folder.path().join("declared.cmd"), "@echo running\r\n").expect("a batch file");
    match Command::new(program_file(&folder.path().join("declared"))).spawn() {
        Ok(mut child) => {
            let ended = child.kill();
            panic!(
                "the batch file started (end: {ended:?}, wait: {:?}), want no start",
                child.wait()
            );
        }
        Err(error) => assert_eq!(
            error.kind(),
            std::io::ErrorKind::NotFound,
            "the start failed with {error}, want a missing declared.exe"
        ),
    }
}
