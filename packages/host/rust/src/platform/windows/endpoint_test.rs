use std::process::{Command, Stdio};

use super::super::super::{Platform, StopSignal};
use super::super::Windows;

/// The command shell of the system, which runs `pause` until its standard input closes.
fn shell() -> String {
    std::env::var("ComSpec").unwrap()
}

/// Starts a shell that runs until its standard input closes.
fn start_reader() -> std::process::Child {
    Command::new(shell())
        .args(["/c", "pause"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

// The wait for a service process answers its end (docs/spec/persistent-services.md#updates).
#[test]
fn the_wait_for_a_service_process_answers_its_end() {
    let mut service = start_reader();
    let pid = service.id();
    let waiter =
        std::thread::spawn(move || Windows.wait_service_process_end(pid, &StopSignal::new()));
    drop(service.stdin.take());
    assert_eq!(waiter.join().unwrap(), Ok(true));
    assert!(service.wait().unwrap().success());
}

// A process that does not exist has ended.
#[test]
fn a_service_process_that_does_not_exist_has_ended() {
    let mut service = Command::new(shell())
        .args(["/c", "exit 0"])
        .spawn()
        .unwrap();
    let pid = service.id();
    assert!(service.wait().unwrap().success());
    drop(service);
    assert_eq!(
        Windows.wait_service_process_end(pid, &StopSignal::new()),
        Ok(true),
        "ended"
    );
    assert_eq!(
        Windows.wait_service_process_end(0, &StopSignal::new()),
        Ok(true),
        "pid 0"
    );
}

// The stop ends the wait for a service process that runs, which answers that the process did not end; a stopped signal
// answers so at once.
#[test]
fn the_stop_ends_the_wait_for_a_service_process() {
    let mut service = start_reader();
    let pid = service.id();
    let stop = std::sync::Arc::new(StopSignal::new());
    let waiting = std::sync::Arc::clone(&stop);
    let waiter = std::thread::spawn(move || Windows.wait_service_process_end(pid, &waiting));
    stop.stop();
    assert_eq!(waiter.join().unwrap(), Ok(false), "stop during the wait");
    assert_eq!(
        Windows.wait_service_process_end(pid, &stop),
        Ok(false),
        "stopped signal"
    );
    drop(service.stdin.take());
    assert!(service.wait().unwrap().success());
}
