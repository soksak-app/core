#![cfg(windows)]

#[path = "../../support/process_wait.rs"]
mod support;

use support::run;

// contract: cli.process-wait.platform-answers-by-its-implementation
#[test]
fn process_wait_reports_unsupported_platform() {
    let pid = std::process::id().to_string();
    let (code, stdout, stderr) = run(&["process", "wait", &pid]);
    assert_eq!(code, 1, "stdout={stdout:?} stderr={stderr:?}");
    assert!(stdout.is_empty(), "stdout={stdout:?}");
    assert!(
        stderr.contains("interrupt signals is not implemented on windows"),
        "{stderr}"
    );
}
