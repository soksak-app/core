//! The run of a program by a test with the use of its parent's wait: the exit status, the output, the time from its start to its end
//! and, where the wait of the system gives them, its peak resident size and CPU time (platform/<os>/signal_end.rs). A program that
//! a signal ended fails the test with a line `SOKSAK-SIGNAL-END <json>`, which the test runner records with the memory state, the
//! processes and the kernel lines of the system at that time (docs/operations/examples.md#signal-ends).

#![allow(dead_code)]

use std::io::Read;
use std::process::{Command, ExitStatus};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[path = "platform/platform.rs"]
mod platform;

/// The start of the line that names a program that a signal ended; the test runner reads the JSON after it.
pub const SIGNAL_END_PREFIX: &str = "SOKSAK-SIGNAL-END ";

/// The use of a program that the wait of its parent read.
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
    /// The use of the program, where the wait of the system reads it.
    pub usage: Option<Usage>,
}

fn now_us() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after the epoch")
        .as_micros()
}

/// Runs the command, whose standard output and error the caller set to pipes, reads both to their end and waits for it with the wait
/// of the system (platform::wait).
// On Unix the wait reaps the child with wait4, which Child::wait cannot do with the use of the child.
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
    let (status, usage) = platform::wait(&mut child);
    let elapsed = started.elapsed();
    let ended_us = now_us();
    Ended {
        pid,
        status,
        stdout: stdout.join().expect("the reader of the standard output"),
        stderr: stderr.join().expect("the reader of the standard error"),
        elapsed,
        started_us,
        ended_us,
        usage: usage.map(
            |(peak_resident_bytes, user_seconds, system_seconds)| Usage {
                peak_resident_bytes,
                user_seconds,
                system_seconds,
            },
        ),
    }
}

impl Ended {
    /// The use of a program that a signal ended, which only the wait4 of Unix gives; Windows ends no program by a signal.
    fn usage_of_signal_end(&self) -> &Usage {
        self.usage
            .as_ref()
            .expect("a program that a signal ended was waited for with wait4")
    }

    /// The `SOKSAK-SIGNAL-END` line of a program that the signal `signal` ended, run as `command`.
    pub fn signal_line(&self, signal: i32, command: &str) -> String {
        let usage = self.usage_of_signal_end();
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
                "peak_resident_bytes": usage.peak_resident_bytes,
                "user_seconds": usage.user_seconds,
                "system_seconds": usage.system_seconds,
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
        let signal = platform::signal(&self.status).expect("a status without a code has a signal");
        let usage = self.usage_of_signal_end();
        panic!(
            "{command} ended by the signal Some({signal}) without an exit status {} ms after its start, with {} bytes of standard output, a peak resident size of {} bytes and {:.3} s user and {:.3} s system CPU time; standard error: {}\n{}",
            self.elapsed.as_millis(),
            self.stdout.len(),
            usage.peak_resident_bytes,
            usage.user_seconds,
            usage.system_seconds,
            String::from_utf8_lossy(&self.stderr),
            self.signal_line(signal, command),
        )
    }
}
