//! The program name and the exit signal of a child process, read and set with the Unix extensions of the standard library.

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
