//! The endpoint socket and the waits for service processes of the macOS module (endpoint.rs).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::sync::Arc;

use super::super::{Platform, StopSignal};
use super::Darwin;
use super::endpoint::listen;

/// Starts a shell that runs until its standard input closes.
fn start_reader() -> std::process::Child {
    Command::new("/bin/sh")
        .args(["-c", "cat >/dev/null"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap()
}

/// The number of a process that ended and was reaped.
fn ended_pid() -> u32 {
    let mut service = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    let pid = service.id();
    assert!(service.wait().unwrap().success());
    pid
}

// The wait for a service process answers its end, also while the process stays a zombie that no wait reaped
// (docs/spec/persistent-services.md#updates).
// contract: platform.darwin.service-process-wait-answers-its-end
#[test]
fn the_wait_for_a_service_process_answers_its_end() {
    let mut service = start_reader();
    let pid = service.id();
    let waiter =
        std::thread::spawn(move || Darwin.wait_service_process_end(pid, &StopSignal::new()));
    drop(service.stdin.take());
    assert_eq!(waiter.join().unwrap(), Ok(true));
    assert!(service.wait().unwrap().success());
}

// A process that does not exist has ended.
// contract: platform.darwin.missing-service-process-has-ended
#[test]
fn a_service_process_that_does_not_exist_has_ended() {
    assert_eq!(
        Darwin.wait_service_process_end(ended_pid(), &StopSignal::new()),
        Ok(true),
        "reaped"
    );
    assert_eq!(
        Darwin.wait_service_process_end(0, &StopSignal::new()),
        Ok(true),
        "pid 0"
    );
}

// The stop ends the wait for a service process that runs, which answers that the process did not end; a stopped signal
// answers so at once.
// contract: platform.darwin.stop-ends-the-service-process-wait
#[test]
fn the_stop_ends_the_wait_for_a_service_process() {
    let mut service = start_reader();
    let pid = service.id();
    let stop = Arc::new(StopSignal::new());
    let waiting = Arc::clone(&stop);
    let waiter = std::thread::spawn(move || Darwin.wait_service_process_end(pid, &waiting));
    stop.stop();
    assert_eq!(waiter.join().unwrap(), Ok(false), "stop during the wait");
    assert_eq!(
        Darwin.wait_service_process_end(pid, &stop),
        Ok(false),
        "stopped signal"
    );
    drop(service.stdin.take());
    assert!(service.wait().unwrap().success());
}

// The endpoint socket lies in a directory of the user alone with the mode 0600, after the sockets that ended processes left are
// removed and the sockets of live processes are kept; a directory that others can open or that is a file is refused, and a
// socket path over the limit of a unix socket address is refused before the directory is made.
// contract: platform.darwin.endpoint-socket-is-private
#[test]
fn the_endpoint_socket_is_private() {
    let folder = crate::test_folder::Folder::new();
    let directory = folder.path().join("sockets");
    fs::create_dir(&directory).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    let ended = directory.join(format!("test-{}.sock", ended_pid()));
    // launchd, process 1, runs as long as the system, so its socket stays.
    let live = directory.join("test-1.sock");
    fs::write(&ended, b"").unwrap();
    fs::write(&live, b"").unwrap();
    let listener = listen(&directory, "test").unwrap();
    let want = directory.join(format!("test-{}.sock", std::process::id()));
    assert_eq!(
        (listener.transport(), listener.address()),
        ("unix", want.display().to_string())
    );
    assert_eq!(
        fs::metadata(&want).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(!ended.exists(), "the socket of an ended process stays");
    assert!(live.exists(), "the socket of a live process was removed");
    listener.remove();

    let open = folder.path().join("open");
    fs::create_dir(&open).unwrap();
    fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        listen(&open, "test").err(),
        Some(format!("{} has mode 755, want 700", open.display()))
    );
    let file = folder.path().join("file");
    fs::write(&file, b"").unwrap();
    assert_eq!(
        listen(&file, "test").err(),
        Some(format!("{} is not a directory", file.display()))
    );
    let long = folder.path().join("d".repeat(100));
    let refused = listen(&long, "test").err().unwrap_or_default();
    assert!(
        refused.contains("over the limit of 103 bytes of a unix socket address"),
        "a long socket path answered {refused:?}"
    );
    assert!(
        !long.exists(),
        "a refused long socket path made its directory"
    );
}
