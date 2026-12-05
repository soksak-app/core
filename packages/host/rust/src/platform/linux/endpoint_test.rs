use std::process::{Command, Stdio};

use super::super::{Platform, StopSignal};
use super::Linux;

/// Starts a shell that runs until its standard input closes.
fn start_reader() -> std::process::Child {
    Command::new("/bin/sh")
        .args(["-c", "cat >/dev/null"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap()
}

// The wait for a service process answers its end, also while the process stays a zombie that no wait reaped
// (docs/spec/persistent-services.md#updates).
// contract: platform.linux.service-process-wait-answers-its-end
#[test]
fn the_wait_for_a_service_process_answers_its_end() {
    let mut service = start_reader();
    let pid = service.id();
    let waiter =
        std::thread::spawn(move || Linux.wait_service_process_end(pid, &StopSignal::new()));
    drop(service.stdin.take());
    assert_eq!(waiter.join().unwrap(), Ok(true));
    assert!(service.wait().unwrap().success());
}

// A process that does not exist has ended.
// contract: platform.linux.missing-service-process-has-ended
#[test]
fn a_service_process_that_does_not_exist_has_ended() {
    let mut service = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    let pid = service.id();
    assert!(service.wait().unwrap().success());
    assert_eq!(
        Linux.wait_service_process_end(pid, &StopSignal::new()),
        Ok(true),
        "reaped"
    );
    assert_eq!(
        Linux.wait_service_process_end(0, &StopSignal::new()),
        Ok(true),
        "pid 0"
    );
}

// The stop ends the wait for a service process that runs, which answers that the process did not end; a stopped signal
// answers so at once.
// contract: platform.linux.stop-ends-the-service-process-wait
#[test]
fn the_stop_ends_the_wait_for_a_service_process() {
    let mut service = start_reader();
    let pid = service.id();
    let stop = std::sync::Arc::new(StopSignal::new());
    let waiting = std::sync::Arc::clone(&stop);
    let waiter = std::thread::spawn(move || Linux.wait_service_process_end(pid, &waiting));
    stop.stop();
    assert_eq!(waiter.join().unwrap(), Ok(false), "stop during the wait");
    assert_eq!(
        Linux.wait_service_process_end(pid, &stop),
        Ok(false),
        "stopped signal"
    );
    drop(service.stdin.take());
    assert!(service.wait().unwrap().success());
}
