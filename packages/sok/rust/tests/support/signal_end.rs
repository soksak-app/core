//! The run of a program by a test with the use of its parent's wait: the exit status, the output, the time from its start to its end
//! and, from wait4, its peak resident size and CPU time. A program that a signal ended fails the test with a line
//! `SOKSAK-SIGNAL-END <json>`, which the test runner records with the memory state, the processes and the kernel lines of the system
//! at that time (docs/operations/examples.md#signal-ends).

#![allow(dead_code)]

use std::io::Read;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The start of the line that names a program that a signal ended; the test runner reads the JSON after it.
pub const SIGNAL_END_PREFIX: &str = "SOKSAK-SIGNAL-END ";

/// The use of a program that wait4 of its parent read.
pub struct Usage {
    pub peak_resident_bytes: u64,
    pub user_seconds: f64,
    pub system_seconds: f64,
}

/// A program that ended, with its output and its use.
pub struct Ended {
    pub pid: u32,
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub elapsed: Duration,
    pub started_us: u128,
    pub ended_us: u128,
    pub usage: Usage,
}

fn now_us() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after the epoch")
        .as_micros()
}

fn seconds(time: libc::timeval) -> f64 {
    time.tv_sec as f64 + time.tv_usec as f64 / 1e6
}

/// Runs the command, whose standard output and error the caller set to pipes, reads both to their end and waits for it with wait4.
// wait4 below reaps the child, which Child::wait cannot do with the use of the child.
#[allow(clippy::zombie_processes)]
pub fn run(command: &mut Command) -> Ended {
    let started_us = now_us();
    let started = Instant::now();
    let mut child = command.spawn().expect("run the program");
    let pid = child.id();
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                pipe.read_to_end(&mut bytes).expect("read the output");
            }
            bytes
        })
    };
    let stdout = read(
        child
            .stdout
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
    );
    let stderr = read(
        child
            .stderr
            .take()
            .map(|pipe| Box::new(pipe) as Box<dyn Read + Send>),
    );
    let mut status: libc::c_int = 0;
    // SAFETY: rusage is a plain C structure that wait4 fills.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: wait4 reaps the child of this process with the given pid and writes the two structures it is given.
        let reaped = unsafe { libc::wait4(pid as libc::pid_t, &mut status, 0, &mut usage) };
        if reaped == pid as libc::pid_t {
            break;
        }
        let error = std::io::Error::last_os_error();
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::Interrupted,
            "wait4 of {pid}: {error}"
        );
    }
    let elapsed = started.elapsed();
    let ended_us = now_us();
    // ru_maxrss counts bytes on macOS and KiB on Linux.
    let unit: u64 = if cfg!(target_os = "macos") { 1 } else { 1024 };
    Ended {
        pid,
        status: ExitStatus::from_raw(status),
        stdout: stdout.join().expect("the reader of the standard output"),
        stderr: stderr.join().expect("the reader of the standard error"),
        elapsed,
        started_us,
        ended_us,
        usage: Usage {
            peak_resident_bytes: usage.ru_maxrss as u64 * unit,
            user_seconds: seconds(usage.ru_utime),
            system_seconds: seconds(usage.ru_stime),
        },
    }
}

impl Ended {
    /// The `SOKSAK-SIGNAL-END` line of a program that the signal `signal` ended, run as `command`.
    pub fn signal_line(&self, signal: i32, command: &str) -> String {
        let value = serde_json::json!({
            "pid": self.pid,
            "signal": signal,
            "command": command,
            "started_us": self.started_us as u64,
            "ended_us": self.ended_us as u64,
            "elapsed_ms": self.elapsed.as_millis() as u64,
            "stdout_bytes": self.stdout.len(),
            "usage": {
                "source": "wait4",
                "peak_resident_bytes": self.usage.peak_resident_bytes,
                "user_seconds": self.usage.user_seconds,
                "system_seconds": self.usage.system_seconds,
            },
        });
        format!("{SIGNAL_END_PREFIX}{value}")
    }

    /// The exit status of the program `command`. A program that a signal ended has none: the test fails with the signal, the time from
    /// its start to its end, the bytes of its standard output, its peak resident size and CPU time, its standard error and the
    /// `SOKSAK-SIGNAL-END` line on a line of its own, so an end at the start of the process tells from an end while it ran.
    pub fn code(&self, command: &str) -> i32 {
        if let Some(code) = self.status.code() {
            return code;
        }
        let signal = self
            .status
            .signal()
            .expect("a status without a code has a signal");
        panic!(
            "{command} ended by the signal Some({signal}) without an exit status {} ms after its start, with {} bytes of standard output, a peak resident size of {} bytes and {:.3} s user and {:.3} s system CPU time; standard error: {}\n{}",
            self.elapsed.as_millis(),
            self.stdout.len(),
            self.usage.peak_resident_bytes,
            self.usage.user_seconds,
            self.usage.system_seconds,
            String::from_utf8_lossy(&self.stderr),
            self.signal_line(signal, command),
        )
    }
}
