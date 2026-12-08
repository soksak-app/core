//! The outcome of a child check: a test that runs its own binary for one scenario in a fresh process.
//!
//! A child that calls `start_standard_error` writes its standard error, and so the message of a panic, to the standard error file
//! of its configuration folder, and its event log lies in the same folder. That folder is removed when the test ends, so a child
//! that failed would leave no cause; the report of a failed child names the files of its `logs` folder with their text.

#![allow(dead_code)]

use std::path::Path;
use std::process::{Command, Output, Stdio};

/// The output of `command` while this process holds the standard input of the child open, so a child that waits for the end of
/// its input (`wait_for_end`) waits until it ends itself; a child that never ends leaves the check to the limit of its runner.
pub fn output_with_open_input(command: &mut Command) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = child.stdin.take();
    let output = child.wait_with_output().unwrap();
    drop(input);
    output
}

/// Waits for the end of the standard input, which the parent holds open while it waits for the child
/// (`output_with_open_input`). The read blocks in a system call until an end that the child expects, such as a panic hook that
/// ends the process, ends it; reaching the end of the input is the failure, with status 4.
pub fn wait_for_end() -> ! {
    let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut Vec::new());
    std::process::exit(4);
}

/// Fails with the cause of the child when it did not succeed: its exit status, its output and error output, and every standard
/// error file and event log in the `logs` folder of `config`, its configuration folder.
pub fn require_success(output: &Output, config: &Path) {
    if output.status.success() {
        return;
    }
    panic!("{}", report(output, config));
}

/// The text that states the outcome of the child and the files of the `logs` folder of `config`.
pub fn report(output: &Output, config: &Path) -> String {
    let mut text = format!(
        "child ended with {:?}\noutput: {}\nerror output: {}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    text.push_str(&logs(config));
    text
}

/// The standard error files and the event logs of the `logs` folder of `config`, each with its name, in name order.
pub fn logs(config: &Path) -> String {
    let folder = config.join("logs");
    let mut paths: Vec<_> = match std::fs::read_dir(&folder) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .collect(),
        Err(error) => return format!("\n{}: {error}", folder.display()),
    };
    paths.retain(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".stderr") || name.ends_with(".jsonl"))
    });
    paths.sort();
    let mut text = String::new();
    for path in paths {
        let content =
            std::fs::read_to_string(&path).unwrap_or_else(|error| format!("cannot read: {error}"));
        text.push_str(&format!("\n--- {}\n{content}", path.display()));
    }
    if text.is_empty() {
        text = format!(
            "\n{} holds no standard error file and no event log",
            folder.display()
        );
    }
    text
}

/// The identifier of a process that ran and ended: this test binary, which lists no test and exits. The check that needs an
/// identifier that no running process has starts the same program on every system.
pub fn ended_pid() -> u32 {
    let mut ended = Command::new(std::env::current_exe().unwrap())
        .args(["--list", "--exact", "soksak-no-such-test"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let pid = ended.id();
    let status = ended.wait().unwrap();
    assert!(status.success(), "the ended process exited with {status}");
    pid
}

/// A process that reads its standard input, whose write end it holds, until its end: the sidecar fixture program with an
/// empty control file (docs/spec/cases/sidecars/fixture.go) in a folder of its own, so the same program runs on every system.
/// The reader ends in drop before its folder, whose program file a running process keeps on Windows.
pub struct InputReader {
    child: std::process::Child,
    /// The folder of the program of the reader, removed by `end`.
    folder: Option<crate::folder::Folder>,
}

impl InputReader {
    /// Starts the reader with its output and error output closed to the test.
    pub fn start() -> Self {
        let folder = crate::folder::Folder::new();
        folder.fixture("reader", "");
        let platform = soksak_sok::platform::current().unwrap_or_else(|error| panic!("{error}"));
        let child = Command::new(platform.program_file(&folder.path().join("reader")))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        InputReader {
            child,
            folder: Some(folder),
        }
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn kill(&mut self) -> std::io::Result<()> {
        self.child.kill()
    }

    pub fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        self.child.wait()
    }

    /// Ends the reader and removes the folder of its program. An owner that shares the reader with a thread that outlives the
    /// test calls it, because such a reader is never dropped and its folder would stay in the temporary folder of the test.
    pub fn end(&mut self) {
        // A reader that has ended already refuses the kill, and the wait returns its status.
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.folder.take();
    }
}

impl Drop for InputReader {
    fn drop(&mut self) {
        self.end();
    }
}
