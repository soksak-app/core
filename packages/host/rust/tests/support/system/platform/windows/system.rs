//! The system calls of the integration tests on Windows. The termination of a child is a console control event of its process group;
//! each other call is not implemented and names its operation (unsupported.rs).

use std::os::windows::process::CommandExt;
use std::process::{Command, ExitStatus};

use windows::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};

#[path = "unsupported.rs"]
mod unsupported;

pub use unsupported::*;

/// The flag of a process that leads a process group of its own (CREATE_NEW_PROCESS_GROUP).
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// The exit code of a process that the default handler of a console control event ended (STATUS_CONTROL_C_EXIT).
const STATUS_CONTROL_C_EXIT: u32 = 0xC000_013A;

/// Makes command start as the leader of a process group of its own, so the termination that it raises reaches only its group.
pub fn own_termination_group(command: &mut Command) {
    command.creation_flags(CREATE_NEW_PROCESS_GROUP);
}

/// Raises the termination of this process: the break event of the console to the process group that this process leads.
pub fn raise_termination() -> std::io::Result<()> {
    // SAFETY: the function takes the event and the group by value.
    unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, std::process::id()) }
        .map_err(std::io::Error::other)
}

/// Whether an ended process ended by the default handler of a console control event.
pub fn ended_by_termination(status: ExitStatus) -> bool {
    status.code().map(|code| code as u32) == Some(STATUS_CONTROL_C_EXIT)
}
