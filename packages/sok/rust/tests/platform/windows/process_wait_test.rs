#![cfg(windows)]

use std::io::Read;
use std::process::{Child, Command, Stdio};

use serde_json::Value;

#[path = "../../support/process_wait.rs"]
mod support;

use support::run;

/// The role of this test binary as a child: `stdin` runs until the test closes its standard input, `exit` ends at once.
const CHILD: &str = "SOKSAK_PROCESS_WAIT_CHILD";

/// The body of the child: the test named by `--exact` returns at once in the parent and acts as the child in the child.
// contract: cli.process-wait.takes-no-time-limit, cli.process-wait.reports-pid-absent
#[test]
fn controlled_child() {
    if std::env::var(CHILD).as_deref() == Ok("stdin") {
        let mut input = Vec::new();
        std::io::stdin()
            .read_to_end(&mut input)
            .expect("read stdin");
    }
}

/// Starts this test binary as a child in the role.
fn start_child(role: &str) -> Child {
    let executable = std::env::current_exe().expect("test executable");
    Command::new(executable)
        .args(["--exact", "controlled_child", "--nocapture"])
        .env(CHILD, role)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("start controlled process")
}

// The wait has no time limit: it answers when the process the test controls exits, which the test causes by closing the
// standard input of the process.
// contract: cli.process-wait.takes-no-time-limit, cli.process-wait.platform-answers-by-its-implementation
#[test]
fn process_wait_ends_by_the_exit_of_the_process() {
    let mut child = start_child("stdin");
    let pid = child.id().to_string();
    let waiting = {
        let pid = pid.clone();
        std::thread::spawn(move || run(&["process", "wait", &pid]))
    };
    drop(child.stdin.take());
    let status = child.wait().expect("reap controlled process");
    assert!(status.success(), "child exit status was {status}");
    let (code, stdout, stderr) = waiting.join().expect("process wait thread");
    assert_eq!(code, 0, "stdout={stdout:?} stderr={stderr:?}");
    assert!(stderr.is_empty(), "stderr={stderr:?}");
    let result: Value = serde_json::from_str(&stdout).expect("process wait JSON");
    assert_eq!(result["pid"], pid.parse::<u32>().expect("pid number"));
    assert_eq!(result["ended"], true);
}

// contract: cli.process-wait.reports-pid-absent
#[test]
fn process_wait_reports_an_already_ended_pid() {
    let mut child = start_child("exit");
    drop(child.stdin.take());
    let pid = child.id();
    let status = child.wait().expect("reap controlled process");
    assert!(status.success(), "child exit status was {status}");
    drop(child);

    let pid = pid.to_string();
    let config = std::env::temp_dir().join("sok-process-wait");
    let config = config.to_str().expect("temporary folder is UTF-8");
    let (code, stdout, stderr) = run(&["process", "wait", &pid, "--config-dir", config]);
    assert_eq!(code, 0, "stdout={stdout:?} stderr={stderr:?}");
    assert!(stderr.is_empty(), "stderr={stderr:?}");
    let result: Value = serde_json::from_str(&stdout).expect("process wait JSON");
    assert_eq!(result["pid"], pid.parse::<u32>().expect("pid number"));
    assert_eq!(result["ended"], true);
}
