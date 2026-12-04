#![cfg(windows)]

use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use soksak_sok::platform;

// contract: sidecars-transport.endpoint.zombie-service-does-not-exist
#[test]
fn an_ended_service_process_does_not_exist() {
    // The test holds the handle of the child after its end, so the process object stays until the child is dropped; an ended
    // process must not exist, so the decision to discard a stale endpoint and respawn is not blocked by it.
    let mut child = Command::new("cmd")
        .args(["/c", "exit 0"])
        .stdout(Stdio::null())
        .spawn()
        .expect("start cmd");
    let platform = platform::current().expect("select platform");
    platform
        .wait_process_end(child.id() as i32)
        .expect("the child ended");
    let exists = platform
        .service_process_exists(child.id(), SystemTime::now())
        .expect("inspect the ended child");
    assert!(!exists, "a process that ended must not exist after its end");
    let error = platform.process_running(child.id() as i32).unwrap_err();
    assert!(error.contains("is not running"), "{error}");
    child.wait().expect("reap cmd");
}

// contract: sidecars-transport.endpoint.zombie-service-does-not-exist
#[test]
fn a_live_service_process_exists_until_another_started_after_the_publication() {
    let platform = platform::current().expect("select platform");
    let pid = std::process::id();
    platform
        .process_running(pid as i32)
        .expect("the test process runs");
    assert!(
        platform
            .service_process_exists(pid, SystemTime::now())
            .expect("inspect the test process"),
        "the live test process published before now"
    );
    let long_ago = SystemTime::now() - Duration::from_secs(365 * 24 * 3600);
    assert!(
        !platform
            .service_process_exists(pid, long_ago)
            .expect("inspect the test process"),
        "a process that started after the publication received its pid later"
    );
}
