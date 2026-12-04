use super::child_process::{exit_signal, set_program_name};

// A program that the host starts receives the declared name as its first argument, the name by which it knows itself.
#[test]
fn a_started_program_receives_its_name_as_its_first_argument() {
    let mut command = std::process::Command::new("/bin/sh");
    set_program_name(&mut command, "declared-name");
    let output = command.args(["-c", "printf %s \"$0\""]).output().unwrap();
    assert!(output.status.success(), "sh: {output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "declared-name");
}

// The exit signal names the signal that ended a process, and is None for a process that exited with a code.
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
