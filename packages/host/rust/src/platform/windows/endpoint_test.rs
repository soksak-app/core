use std::process::{Command, Stdio};

use super::super::super::{Platform, StopSignal};
use super::super::Windows;

// contract: platform.windows.persistent.service-pipe-connects
#[test]
fn the_connection_to_a_service_pipe_carries_lines() {
    use std::io::{Read, Write};
    // The listener of the endpoint stands in for a service: a service listens on a pipe of the same form.
    let folder = crate::test_folder::Folder::new();
    let listener = Windows
        .endpoint_listen(folder.path(), "test-service")
        .unwrap();
    let mut client = Windows.connect_service(&listener.address()).unwrap();
    let mut service = listener.accept().unwrap();
    client.write_all(b"hello\n").unwrap();
    let mut buffer = [0u8; 16];
    let read = service.read(&mut buffer).unwrap();
    assert_eq!(&buffer[..read], b"hello\n");
    service.write_all(b"ok\n").unwrap();
    let (read, image) = client.receive(&mut buffer).unwrap();
    assert_eq!(&buffer[..read], b"ok\n");
    assert!(image.is_none());
    // The shutdown ends a read of a clone of the same end, as it ends the read thread of the host.
    let mut reader = client.try_clone().unwrap();
    let reading = std::thread::spawn(move || {
        reader
            .read(&mut [0u8; 16])
            .map_err(|error| error.to_string())
    });
    client.shutdown().unwrap();
    assert_eq!(reading.join().unwrap(), Ok(0));
    assert!(
        Windows
            .connect_service(r"\\.\pipe\soksak-service-missing-0")
            .is_err(),
        "a connection to a pipe that does not exist succeeded"
    );
    listener.remove();
}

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
// contract: platform.windows.persistent.service-process-wait-answers-its-end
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
// contract: platform.windows.persistent.service-process-wait-answers-its-end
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
// contract: platform.windows.persistent.service-process-wait-answers-its-end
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

// A connection whose client has gone closes without an error, and a second close of it is no error either: the close cancels the
// operations of the pipe end, and a pipe end without one answers ERROR_NOT_FOUND, which the close takes as no failure.
// contract: endpoint.transport.closing-a-disconnected-connection-succeeds
#[test]
fn closing_an_already_disconnected_connection_succeeds() {
    let folder = crate::test_folder::Folder::new();
    let listener = Windows
        .endpoint_listen(folder.path(), "test-close")
        .unwrap();
    let client = Windows.connect_service(&listener.address()).unwrap();
    let connection = listener.accept().unwrap();
    drop(client);
    assert_eq!(connection.close(), Ok(()));
    assert_eq!(
        connection.close(),
        Ok(()),
        "closing a disconnected connection reported an error"
    );
    listener.remove();
}
