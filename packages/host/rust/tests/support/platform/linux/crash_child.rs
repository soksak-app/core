//! Runs a child whose crash leaves no core dump of the system: the child starts with the core file size limit `RLIMIT_CORE` of 0,
//! which the kernel applies to a core file and which the core dump handlers of the distributions (systemd-coredump, apport) read
//! from the dump and obey (core(5)). The test judges the child by its wait status, which reports whether the kernel dumped a core.

use std::ffi::c_int;
use std::fs::File;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::Command;

/// A started child; `wait` consumes it.
pub struct Child {
    process: std::process::Child,
}

/// The wait status of the child and the number of crashes that ended it without a core dump.
pub struct Outcome {
    pub status: c_int,
    pub handled: c_int,
}

/// The signals whose default action ends the process with a core dump (signal(7)).
const CORE_SIGNALS: [c_int; 10] = [
    libc::SIGQUIT,
    libc::SIGILL,
    libc::SIGTRAP,
    libc::SIGABRT,
    libc::SIGBUS,
    libc::SIGFPE,
    libc::SIGSEGV,
    libc::SIGXCPU,
    libc::SIGXFSZ,
    libc::SIGSYS,
];

/// Starts `path` with `arguments` and the `NAME=VALUE` entry `environment` added to the environment; its standard output and
/// standard error go to `output`. It panics when the entry has no `=` or the start fails.
pub fn spawn(path: &Path, arguments: &[&str], environment: &str, output: &File) -> Child {
    let (name, value) = environment
        .split_once('=')
        .unwrap_or_else(|| panic!("the environment entry {environment:?} has no '='"));
    let mut command = Command::new(path);
    command
        .args(arguments)
        .env(name, value)
        .stdout(output.try_clone().expect("duplicate the output file"))
        .stderr(output.try_clone().expect("duplicate the output file"));
    // SAFETY: the closure runs in the child between fork and exec and calls only setrlimit, which is async-signal-safe.
    unsafe {
        command.pre_exec(|| {
            let limit = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_CORE, &limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let process = command
        .spawn()
        .unwrap_or_else(|error| panic!("start the crash child {}: {error}", path.display()));
    Child { process }
}

/// Waits for the child to end. A crash counts as handled when a signal whose default action dumps a core ended the child and the
/// wait status reports no core dump.
pub fn wait(mut child: Child) -> Outcome {
    let status = child
        .process
        .wait()
        .unwrap_or_else(|error| panic!("wait for the crash child: {error}"));
    let crashed = status
        .signal()
        .is_some_and(|signal| CORE_SIGNALS.contains(&signal));
    Outcome {
        status: status.into_raw(),
        handled: c_int::from(crashed && !status.core_dumped()),
    }
}
