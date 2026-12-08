//! Sidecar persistent transport tests. They use a recorder of the sidecar messages as the window and a service endpoint harness.

use soksak_host_test_support::child;
use soksak_host_test_support::folder;
use soksak_host_test_support::platform::process_exit::wait_exited;
use soksak_host_test_support::test_system;

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::process::Command;

use soksak_host_test_support::records;
use soksak_host_test_support::sidecar_recorder;

use serde_json::value::RawValue;
use sidecar_recorder::{SendAsRecorder, SidecarRecorder, failing_owner, owner};
use soksak_host::sidecars::{
    Message, OutdatedSidecar, RetainedSurface, SidecarDeclaration, SidecarSessionsRequest, Sidecars,
};

fn raw(text: &str) -> Box<RawValue> {
    RawValue::from_string(text.into()).unwrap()
}

type Files = Vec<(&'static str, String)>;

/// One sidecar @fixture/sidecar-echo and the content of its sidecar.json.
fn files(sidecar: &str) -> Files {
    vec![("@fixture/sidecar-echo", sidecar.to_string())]
}

/// The declarations of the sidecars installed in folder.
fn declare(files: &Files, folder: &Path) -> Vec<SidecarDeclaration> {
    files
        .iter()
        .map(|(name, data)| SidecarDeclaration {
            name: name.to_string(),
            folder: folder.to_path_buf(),
            data: data.as_bytes().to_vec(),
            error: None,
            version: "0.0.1".to_string(),
            dependents: Vec::new(),
        })
        .collect()
}

const ECHO: &str = "@fixture/sidecar-echo";

/// The sidecar of the test of the outdated connection event, whose records no other test writes.
const OUTDATED: &str = "@fixture/sidecar-outdated-event";

// contract: sidecars.display-name.is-not-injected-into-child-environment
#[test]
fn sidecar_process_does_not_receive_its_display_name_from_the_host() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let display_name_path = executable_directory.path().join("display-name");
    executable_directory.fixture(
        "echo",
        &format!(
            "record-env SOKSAK_SIDECAR_DISPLAY_NAME {}\nskip-line\nwrite {{\"surface\":\"s1\",\"body\":\"ok\"}}\non any echo\n",
            display_name_path.display()
        ),
    );
    let fixture =
        files(r#"{"executable":"echo","protocol":1,"displayName":"soksak://sidecar/probe"}"#);
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("display-name", "/projects/display-name");
    sidecars.send_as(&owner, ECHO, "s1", &raw("{}")).unwrap();
    let event = events.recv().unwrap();
    assert_eq!(event.surface, "s1");
    let environment = std::fs::read_to_string(&display_name_path).unwrap();
    assert_ne!(
        environment, "soksak://sidecar/probe",
        "host injected the sidecar display name into the child environment"
    );
    sidecars.stop();
}

// contract: sidecars.display-name.requires-canonical-component
#[test]
fn sidecar_declaration_requires_one_display_name_component() {
    for (manifest, reason) in [
        (
            r#"{"executable":"echo","protocol":1}"#,
            "displayName is required",
        ),
        (
            r#"{"executable":"echo","protocol":1,"displayName":1}"#,
            "displayName must be soksak://sidecar/ followed by one lowercase identifier",
        ),
        (
            r#"{"executable":"echo","protocol":1,"displayName":""}"#,
            "displayName must be soksak://sidecar/ followed by one lowercase identifier",
        ),
        (
            r#"{"executable":"echo","protocol":1,"displayName":"soksak://sidecar/"}"#,
            "displayName must be soksak://sidecar/ followed by one lowercase identifier",
        ),
        (
            r#"{"executable":"echo","protocol":1,"displayName":"sok://sidecar/probe"}"#,
            "displayName must be soksak://sidecar/ followed by one lowercase identifier",
        ),
        (
            r#"{"executable":"echo","protocol":1,"displayName":"soksak://plugin/probe"}"#,
            "displayName must be soksak://sidecar/ followed by one lowercase identifier",
        ),
        (
            r#"{"executable":"echo","protocol":1,"displayName":"soksak://sidecar/probe/child"}"#,
            "displayName must be soksak://sidecar/ followed by one lowercase identifier",
        ),
        (
            r#"{"executable":"echo","protocol":1,"displayName":"soksak://sidecar/Probe"}"#,
            "displayName must be soksak://sidecar/ followed by one lowercase identifier",
        ),
    ] {
        let executable_directory = folder::Folder::new();
        let config_directory = folder::Folder::new();
        // The invalid declaration leaves the sidecar undeclared, and a send to it names its sidecar.json and the field.
        let sidecars = Sidecars::<SidecarRecorder>::new(
            &declare(&files(manifest), executable_directory.path()),
            config_directory.path().to_path_buf(),
        )
        .unwrap_or_else(|error| panic!("{manifest}: the construction failed: {error}"));
        let (window, _events) = owner("a", "/projects/a");
        let error = sidecars
            .send_as(&window, "@fixture/sidecar-echo", "s1", &raw("{}"))
            .unwrap_err();
        let path = executable_directory.path().join("sidecar.json");
        assert_eq!(
            error,
            format!(
                "sidecar @fixture/sidecar-echo: {}: {reason}",
                path.display()
            ),
            "{manifest}"
        );
        sidecars.stop();
    }
}

// A page reload sends a sidecar only the detach of each captured image: the persistent service echoes every line that it
// receives, so a message that the reload sent would come back before the marker sent after the reload.
// contract: surfaces.reload.sends-only-image-detaches
#[test]
fn a_page_reload_sends_no_message_to_a_persistent_sidecar_of_the_surface() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("reload.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "reload-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(hello["token"], "reload-token");
        stream
            .write_all(b"{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}\n")
            .unwrap();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            if request["operation"] == "close-owner" {
                let reply = serde_json::json!({
                    "operation": "closed-owner",
                    "request": request["request"],
                    "ok": true
                });
                writeln!(stream, "{reply}").unwrap();
                return;
            }
            stream.write_all(line.as_bytes()).unwrap();
        }
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("first", "/projects/first");
    sidecars
        .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    let opened = events.recv().unwrap();
    assert!(opened.body.get().contains("open"), "{}", opened.body.get());

    soksak_host::windows::reload_surface_sidecars(
        &sidecars,
        &owner,
        &soksak_host::images::Images::default(),
        Vec::new(),
        Arc::new(|_| {}),
    )
    .unwrap();
    sidecars
        .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"marker"}"#))
        .unwrap();
    let next = events.recv().unwrap();
    assert!(
        next.body.get().contains("marker"),
        "the reload sent {} to the persistent sidecar of the surface",
        next.body.get()
    );
    sidecars.stop();
    service.join().unwrap();
}

// contract: sidecars-transport.endpoint.concurrent-hosts-share-authenticated-service, sidecars-transport.hello.declares-protocol-one
#[test]
fn concurrent_hosts_share_an_authenticated_service_endpoint() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("s.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "test-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();

    // Each connection is handled by a thread, so that, as in a real service, a hello is not queued behind the request
    // round trip of another connection. The service keeps both connections until the stop of the check: a closed
    // connection makes its host connect again (V5-106), and a host that the ended service refuses starts the service,
    // which writes into the configuration folder while the check removes it. It answers close-owner as a service does.
    let service = std::thread::spawn(move || {
        let mut workers = Vec::new();
        for stream in listener.incoming().take(2) {
            let mut stream = stream.unwrap();
            workers.push(std::thread::spawn(move || {
                let reader_stream = stream.try_clone().unwrap();
                let mut reader = BufReader::new(reader_stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
                assert_eq!(hello["operation"], "hello");
                assert_eq!(hello["protocol"], 1);
                assert_eq!(hello["token"], "test-token");
                stream
                    .write_all(
                        br#"{"operation":"hello","protocol":1,"ok":true}
"#,
                    )
                    .unwrap();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => return,
                        Ok(_) => {}
                    }
                    let request: serde_json::Value = serde_json::from_str(&line).unwrap();
                    if request["operation"] == "close-owner" {
                        let reply = serde_json::json!({
                            "operation": "closed-owner",
                            "request": request["request"],
                            "ok": true
                        });
                        writeln!(stream, "{reply}").unwrap();
                        return;
                    }
                    stream.write_all(line.as_bytes()).unwrap();
                }
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let first = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let second = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (first_owner, first_events) = owner("first", "/projects/first");
    let (second_owner, second_events) = owner("second", "/projects/second");
    first
        .send_as(&first_owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    second
        .send_as(&second_owner, ECHO, "s2", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(first_events.recv().unwrap().surface, "s1");
    assert_eq!(second_events.recv().unwrap().surface, "s2");
    // The hosts stop before the service ends, so no host connects again or starts the service. The service answers
    // close-owner and shutdown, which end the stop; a stop that waits past them stops at the limit of the runner.
    first.stop();
    second.stop();
    service.join().unwrap();
    assert!(
        !config_directory.path().join("logs").exists(),
        "a host started the service after the check ended it"
    );
}

// contract: sidecars-transport.endpoint.concurrent-hosts-share-authenticated-service, sidecars-transport.hello.declares-protocol-one, sidecars-transport.reconnect.after-connection-loss-preserves-owner
#[test]
fn persistent_transport_reconnects_after_connection_loss_and_preserves_owner() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("reconnect.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "reconnect-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let service = thread::spawn(move || {
        let mut workers = Vec::new();
        // This service does not cut a connection arbitrarily (so that the automatic restart of V5-106 does not race
        // with the connection order). It cuts only the connection that received a `drop` request and returns the other
        // requests. It answers close-owner with a failure, which ends the close of the stop.
        for _ in 0..4 {
            let (mut stream, _) = match listener.accept() {
                Ok((stream, _)) => (stream, ()),
                Err(_) => break,
            };
            workers.push(thread::spawn(move || {
                stream
                    .set_read_timeout(Some(Duration::from_secs(30)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
                assert_eq!(hello["operation"], "hello");
                assert_eq!(hello["protocol"], 1);
                assert_eq!(hello["token"], "reconnect-token");
                stream
                    .write_all(
                        br#"{"operation":"hello","protocol":1,"ok":true}
"#,
                    )
                    .unwrap();
                loop {
                    line.clear();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => return,
                        Ok(_) => {}
                    }
                    let request: serde_json::Value = serde_json::from_str(&line).unwrap();
                    if request["operation"] == "close-owner" {
                        let reply = serde_json::json!({
                            "operation": "closed-owner",
                            "request": request["request"],
                            "ok": false,
                            "error": "test close"
                        });
                        writeln!(stream, "{reply}").unwrap();
                        return;
                    }
                    // The operation of a page request is inside the body. drop is the check signal that cuts this
                    // connection.
                    if request["body"]["operation"] == "drop" {
                        stream.shutdown(Shutdown::Both).unwrap();
                        return;
                    }
                    stream.write_all(line.as_bytes()).unwrap();
                }
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let first = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let second = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (first_owner, first_events) = owner("first", "/projects/first");
    let (second_owner, second_events) = owner("second", "/projects/second");

    first
        .send_as(&first_owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    second
        .send_as(&second_owner, ECHO, "s2", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(first_events.recv().unwrap().surface, "s1");
    assert_eq!(second_events.recv().unwrap().surface, "s2");
    // Make the service cut the two connections. The cut is awaited as a connection event (V5-106). The automatic
    // restart reacts only to EOF, so the arrival of the connection event of each instance is the evidence that the
    // service cut that connection.
    first
        .send_as(&first_owner, ECHO, "s1", &raw(r#"{"operation":"drop"}"#))
        .unwrap();
    second
        .send_as(&second_owner, ECHO, "s2", &raw(r#"{"operation":"drop"}"#))
        .unwrap();
    let await_revived = |label: &str, events: &Receiver<Message>| loop {
        let message = events
            .recv()
            .unwrap_or_else(|error| panic!("{label} connection event: {error}"));
        let body = message.body.get();
        if body.contains(r#""event":"connection""#) {
            assert!(
                body.contains(r#""connected":true"#),
                "unexpected connection failure notice: {body}"
            );
            return;
        }
    };
    await_revived("first", &first_events);
    await_revived("second", &second_events);

    first
        .send_as(
            &first_owner,
            ECHO,
            "s1",
            &raw(r#"{"operation":"reconnect"}"#),
        )
        .unwrap();
    second
        .send_as(
            &second_owner,
            ECHO,
            "s2",
            &raw(r#"{"operation":"reconnect"}"#),
        )
        .unwrap();
    assert_eq!(first_events.recv().unwrap().surface, "s1");
    assert_eq!(second_events.recv().unwrap().surface, "s2");

    // The service answers close-owner with a failure. A failed close-owner reply ends the stop; a stop that waits past
    // it stops at the limit of the runner.
    first.stop();
    second.stop();
    service.join().unwrap();
}

// contract: sidecars-transport.hello.rejects-unsupported-protocol-without-replacing-endpoint
#[test]
fn persistent_transport_rejects_unsupported_hello_protocol_without_replacing_endpoint() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("protocol-mismatch.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "protocol-mismatch-token"
    });
    let endpoint_bytes = serde_json::to_vec(&endpoint).unwrap();
    let endpoint_path = service_directory.join("endpoint.json");
    std::fs::write(&endpoint_path, &endpoint_bytes).unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut hello = String::new();
        reader.read_line(&mut hello).unwrap();
        let hello: serde_json::Value = serde_json::from_str(&hello).unwrap();
        assert_eq!(hello["operation"], "hello");
        writeln!(
            stream,
            "{{\"operation\":\"hello\",\"protocol\":2,\"ok\":true}}"
        )
        .unwrap();
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("protocol", "/projects/protocol");
    let error = sidecars
        .send_as(&window, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap_err();
    assert!(
        error.contains("protocol mismatch in hello response"),
        "{error}"
    );
    assert_eq!(std::fs::read(&endpoint_path).unwrap(), endpoint_bytes);
    server.join().unwrap();
}

// contract: sidecars-transport.hello.rejects-auth-failure
#[test]
fn persistent_transport_rejects_a_failed_hello() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("auth.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "auth-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut hello = String::new();
        reader.read_line(&mut hello).unwrap();
        writeln!(
            stream,
            "{{\"operation\":\"hello\",\"ok\":false,\"error\":\"authentication or protocol mismatch\"}}"
        )
        .unwrap();
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("auth", "/projects/auth");
    let error = sidecars
        .send_as(&window, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap_err();
    assert!(error.contains("authentication handshake failed"), "{error}");
    server.join().unwrap();
}

// contract: sidecars-transport.endpoint.replaces-dead-service-endpoint
#[test]
fn persistent_transport_replaces_endpoint_left_by_a_dead_service() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("replacement.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let token = "replacement-token";
    let replacement_endpoint = serde_json::json!({
        "protocol": 1,
        "pid": 1,
        "socket": test_system::endpoint_address(&socket_path),
        "token": token
    });
    let stale_pid = child::ended_pid();
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&serde_json::json!({
            "protocol": 1,
            "pid": stale_pid,
            "socket": test_system::endpoint_address(&socket_path),
            "token": "stale-token"
        }))
        .unwrap(),
    )
    .unwrap();

    let replacement = ReplacementService::install(&executable_directory, &replacement_endpoint);
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("replacement", "/projects/replacement");
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(hello["token"], token);
        stream
            .write_all(
                br#"{"operation":"hello","protocol":1,"ok":true}
"#,
            )
            .unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        stream.write_all(line.as_bytes()).unwrap();
        // The stop ends the connection and sends no close-owner (docs/spec/persistent-services.md#service-transport).
        line.clear();
        assert_eq!(
            reader.read_line(&mut line).unwrap(),
            0,
            "the stop sent {line:?} instead of ending the connection"
        );
    });

    sidecars
        .send_as(&owner, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(events.recv().unwrap().surface, "surface");
    assert!(
        !service_directory.join("endpoint.json").exists(),
        "stale endpoint was not removed before the replacement path"
    );
    sidecars.stop();
    service.join().unwrap();
    replacement.end();
}

/// Writes an endpoint whose modification time is `published` and whose pid is `pid`, a live process that is not the
/// publisher, with a socket that does not exist, and checks that a send removes it and connects to the service that the
/// creation path starts (docs/spec/persistent-services.md#endpoint-publisher).
fn replaces_the_endpoint_of_another_process(pid: u32, published: std::time::SystemTime) {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("replacement.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let token = "replacement-token";
    let replacement_endpoint = serde_json::json!({
        "protocol": 1,
        "pid": 1,
        "socket": test_system::endpoint_address(&socket_path),
        "token": token
    });
    let endpoint_path = service_directory.join("endpoint.json");
    std::fs::write(
        &endpoint_path,
        serde_json::to_vec(&serde_json::json!({
            "protocol": 1,
            "pid": pid,
            "socket": test_system::endpoint_address(&service_directory.join("missing.sock")),
            "token": "stale-token"
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::File::options()
        .write(true)
        .open(&endpoint_path)
        .unwrap()
        .set_modified(published)
        .unwrap();

    let replacement = ReplacementService::install(&executable_directory, &replacement_endpoint);
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("stale", "/projects/stale");
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(hello["token"], token);
        stream
            .write_all(
                br#"{"operation":"hello","protocol":1,"ok":true}
"#,
            )
            .unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        stream.write_all(line.as_bytes()).unwrap();
        // The stop ends the connection and sends no close-owner (docs/spec/persistent-services.md#service-transport).
        line.clear();
        assert_eq!(
            reader.read_line(&mut line).unwrap(),
            0,
            "the stop sent {line:?} instead of ending the connection"
        );
    });

    if let Err(error) = sidecars.send_as(&owner, ECHO, "surface", &raw(r#"{"operation":"open"}"#)) {
        panic!("the endpoint of pid {pid}, which did not publish it, was not replaced: {error}");
    }
    assert_eq!(events.recv().unwrap().surface, "surface");
    assert!(
        !endpoint_path.exists(),
        "the stale endpoint was not removed"
    );
    sidecars.stop();
    service.join().unwrap();
    replacement.end();
}

// An endpoint whose pid names a live process that started after the endpoint was published is stale, as the endpoint of
// a machine restart is when its pid belongs to another program: the host removes it and starts the service.
// contract: sidecars-transport.endpoint.replaces-the-endpoint-of-a-reused-pid
#[test]
fn persistent_transport_replaces_the_endpoint_of_a_reused_pid() {
    // The process that holds the pid of the endpoint starts after the publication time, which the modification time of
    // the endpoint states. It reads its input, whose write end the Child holds, so it runs until the check ends it. The
    // publication precedes the start by a second, more than the clock tick in which Linux records a start time
    // (docs/spec/persistent-services.md#endpoint-publisher).
    let published = std::time::SystemTime::now() - Duration::from_secs(1);
    let mut other = child::InputReader::start();
    let pid = other.id();
    let checked =
        std::panic::catch_unwind(|| replaces_the_endpoint_of_another_process(pid, published));
    other.kill().unwrap();
    other.wait().unwrap();
    if let Err(panic) = checked {
        std::panic::resume_unwind(panic);
    }
}

// An endpoint whose pid names a live process of another user is stale, although that process started before the
// publication: the service runs as the user of the host. A check that root does not run uses process 1, the first
// process of the system, which root runs; a check that root runs starts a process of the user nobody (65534).
// The publication time of the endpoint lies after the start of that process, as an endpoint that a service publishes does.
// contract: sidecars-transport.endpoint.foreign-process-is-not-the-publisher
#[test]
fn persistent_transport_replaces_the_endpoint_of_a_process_of_another_user() {
    let (pid, other) = test_system::process_of_another_user().unwrap();
    let checked = std::panic::catch_unwind(|| {
        replaces_the_endpoint_of_another_process(
            pid,
            std::time::SystemTime::now() + Duration::from_secs(60),
        )
    });
    if let Some(mut other) = other {
        other.kill().unwrap();
        other.wait().unwrap();
    }
    if let Err(panic) = checked {
        std::panic::resume_unwind(panic);
    }
}

// contract: sidecars-transport.endpoint.live-unreachable-reported-without-replacement
#[test]
fn persistent_transport_reports_live_but_unreachable_endpoint_without_replacement() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let endpoint_path = service_directory.join("endpoint.json");
    let missing_socket = service_directory.join("missing.sock");
    std::fs::write(
        &endpoint_path,
        serde_json::to_vec(&serde_json::json!({
            "protocol": 1,
            "pid": std::process::id(),
            "socket": test_system::endpoint_address(&missing_socket),
            "token": "live-token"
        }))
        .unwrap(),
    )
    .unwrap();
    let original = std::fs::read(&endpoint_path).unwrap();
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, _events) = owner("unreachable", "/projects/unreachable");
    let error = sidecars
        .send_as(&owner, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap_err();
    assert!(error.contains("connect authenticated service"), "{error}");
    assert_eq!(std::fs::read(&endpoint_path).unwrap(), original);
    sidecars.stop();
}

// contract: sidecars-transport.stop.own-close-is-not-a-read-error
#[test]
fn persistent_stop_does_not_log_its_own_close_as_a_read_error() {
    // The log is the standard error, so the same check runs as a child process and its output is read.
    if std::env::var_os("SOKSAK_OWN_CLOSE_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "persistent_stop_does_not_log_its_own_close_as_a_read_error",
                "--nocapture",
            ])
            .env("SOKSAK_OWN_CLOSE_CHILD", "1")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "the child check failed: {stderr}");
        assert!(
            !stderr.contains("persistent read"),
            "the stop logged its own close of the connection: {stderr}"
        );
        return;
    }
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("own.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "own-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    // The service does not close the connection even after it answered shutdown. The host closes the connection.
    let (release, released) = std::sync::mpsc::channel::<()>();
    let service = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = match request["operation"].as_str() {
                Some("hello") => {
                    serde_json::json!({"operation": "hello", "protocol": 1, "ok": true})
                }
                Some("close-owner") => {
                    serde_json::json!({"operation": "closed-owner", "request": request["request"], "ok": true})
                }
                Some("shutdown") => {
                    serde_json::json!({"operation": "shutdown", "request": request["request"], "ok": true})
                }
                _ => continue,
            };
            writeln!(stream, "{}", reply).unwrap();
        }
        released.recv().unwrap();
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, _events) = owner("own", "/projects/own");
    sidecars
        .send_as(&owner, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    sidecars.stop();
    release.send(()).unwrap();
    service.join().unwrap();
}

// contract: sidecars.stop.stdin-eof-cancels-late-image
#[test]
fn stdio_stop_cancels_an_image_emitted_after_stdin_eof() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let emitted = executable_directory.path().join("late-image-emitted");
    // The program ignores the terminate signal of the stop, so it emits its image after the end of its input; its answer
    // to the open is the event that it set the trap. The image is written at the end of the input, and the emitted file is
    // appended at the same point.
    executable_directory.fixture(
        "echo",
        &format!(
            "ignore-term\nrecord-pid {}\nskip-line\nwrite {{\"surface\":\"surface\",\"body\":{{\"event\":\"opened\"}}}}\nskip-line\non any drop\n\
             at-eof write {{\"surface\":\"surface\",\"body\":{{\"image\":{{\"format\":\"bgra8\",\"generation\":3,\"height\":10,\"name\":\"view\",\"raster\":4,\"scale\":1.0,\"sequence\":5,\"token\":{{\"id\":7,\"kind\":\"iosurface-global\"}},\"width\":10}}}}}}\n\
             at-eof append {} emitted\n",
            executable_directory.path().join("pid").display(),
            emitted.display(),
        ),
    );
    let fixture =
        files(r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1}"#);
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, events) = owner("stdio-late-image", "/projects/stdio-late-image");
    sidecars
        .send_as(&window, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(events.recv().unwrap().body.get(), r#"{"event":"opened"}"#);

    sidecars
        .close_owned(&window, &|surface| surface == "surface")
        .unwrap();
    sidecars.stop();

    assert!(
        emitted.exists(),
        "the child did not emit its transfer image after stdin EOF"
    );
    assert!(
        events.try_recv().is_err(),
        "the late transfer image was delivered after its surface closed"
    );
    let pid = std::fs::read_to_string(executable_directory.path().join("pid")).unwrap();
    assert!(
        !process_is_alive(pid.trim().parse().unwrap()),
        "the stdio sidecar child remained alive after stop"
    );
}

// contract: sidecars.retain.sends-authoritative-layout, sidecars.retain.reports-service-failure
#[test]
fn persistent_retain_sends_only_layout_surfaces() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("retain.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "retain-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();

    let (requests, received) = channel::<serde_json::Value>();
    let service = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut answered = 0;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = match request["operation"].as_str() {
                Some("hello") => {
                    // The service is of the installed version, so the retain replaces nothing.
                    serde_json::json!({"operation": "hello", "protocol": 1, "ok": true, "version": "0.0.1"})
                }
                Some("retain") => {
                    answered += 1;
                    requests.send(request.clone()).unwrap();
                    if answered <= 2 {
                        serde_json::json!({"operation": "retained", "request": request["request"], "ok": true, "closed": 2})
                    } else {
                        serde_json::json!({"operation": "retained", "request": request["request"], "ok": false, "error": "retain failed in the service"})
                    }
                }
                Some("close-owner") => {
                    serde_json::json!({"operation": "closed-owner", "request": request["request"], "ok": true})
                }
                Some("shutdown") => {
                    let reply = serde_json::json!({"operation": "shutdown", "request": request["request"], "ok": true});
                    writeln!(stream, "{}", reply).unwrap();
                    return;
                }
                _ => continue,
            };
            writeln!(stream, "{}", reply).unwrap();
        }
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    // If the layout has no surface and this process sent no surface either, an empty array is sent.
    assert_eq!(
        sidecars.retain_sessions(&[]).unwrap(),
        2,
        "the service's closed count"
    );
    let empty = received.recv().unwrap();
    assert_eq!(empty["surfaces"], serde_json::json!([]), "no kept surface");
    let (owner, _events) = owner("retain", "/live");
    sidecars
        .send_as(&owner, ECHO, "sent", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    let closed = sidecars
        .retain_sessions(&[RetainedSurface {
            surface: "listed".to_string(),
            root: "/project".to_string(),
            plugin: "probe".to_string(),
        }])
        .unwrap();
    assert_eq!(closed, 2, "the service's closed count");
    let request = received.recv().unwrap();
    assert_eq!(
        request["surfaces"],
        serde_json::json!([
            {"surface": "listed", "root": "/project"}
        ]),
        "only the authoritative layout surfaces"
    );
    let error = sidecars.retain_sessions(&[]).unwrap_err();
    assert!(error.contains("retain failed in the service"), "{error}");
    sidecars.stop();
    service.join().unwrap();
}

// A service is in no layout: a retain keeps the sessions of the services of the open windows, under the root of their requests
// and under each root that a sessions answer listed for them, and keeps none of a window that is not open
// (docs/spec/plugins.md#services).
// contract: sidecars.retain.keeps-the-services-of-open-windows
#[test]
fn persistent_retain_keeps_the_services_of_open_windows() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("retain.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "retain-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let entry = |session: &str, surface: &str, root: &str| {
        serde_json::json!({"session": session, "surface": surface, "root": root, "creation": format!("c-{session}"),
            "plugin": "probe", "size": {"width": 640, "height": 384, "scale": 2}, "program": null, "params": null,
            "deferred": false, "started": true})
    };
    // The service holds a session of the service of main under the root of an earlier project, a session of the service of a
    // window that is not open and a session of a tab.
    let listed = serde_json::json!([
        entry("ses-main", "service/main/probe", "/earlier"),
        entry("ses-gone", "service/gone/probe", "/gone"),
        entry("ses-tab", "tab-a", "/project")
    ]);

    let (requests, received) = channel::<serde_json::Value>();
    let service = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = match request["operation"].as_str() {
                Some("hello") => {
                    serde_json::json!({"operation": "hello", "protocol": 1, "ok": true, "version": "0.0.1"})
                }
                Some("sessions") => {
                    serde_json::json!({"operation": "sessions", "request": request["request"], "ok": true, "sessions": listed})
                }
                Some("retain") => {
                    requests.send(request.clone()).unwrap();
                    serde_json::json!({"operation": "retained", "request": request["request"], "ok": true, "closed": 0})
                }
                Some("close-owner") => {
                    serde_json::json!({"operation": "closed-owner", "request": request["request"], "ok": true})
                }
                Some("shutdown") => {
                    let reply = serde_json::json!({"operation": "shutdown", "request": request["request"], "ok": true});
                    writeln!(stream, "{}", reply).unwrap();
                    return;
                }
                _ => continue,
            };
            writeln!(stream, "{}", reply).unwrap();
        }
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let open = Arc::new(Mutex::new(true));
    let main_open = Arc::clone(&open);
    sidecars.on_window_open(move |name| name == "main" && *main_open.lock().unwrap());
    // The page reads the sessions at its start, and the service of main then sends under the project that the window shows.
    sidecars
        .sessions_of(SidecarSessionsRequest {
            sidecar: ECHO.to_string(),
        })
        .unwrap();
    let (owner, _events) = owner("retain", "/live");
    sidecars
        .send_as(
            &owner,
            ECHO,
            "service/main/probe",
            &raw(r#"{"operation":"open"}"#),
        )
        .unwrap();
    let layout = [RetainedSurface {
        surface: "tab-a".to_string(),
        root: "/project".to_string(),
        plugin: "probe".to_string(),
    }];
    sidecars.retain_sessions(&layout).unwrap();
    assert_eq!(
        received.recv().unwrap()["surfaces"],
        serde_json::json!([
            {"surface": "tab-a", "root": "/project"},
            {"surface": "service/main/probe", "root": "/live"},
            {"surface": "service/main/probe", "root": "/earlier"}
        ]),
        "the layout and both roots of the service of the open window"
    );
    // A retain after the window closed keeps no session of its service.
    *open.lock().unwrap() = false;
    sidecars.retain_sessions(&layout).unwrap();
    assert_eq!(
        received.recv().unwrap()["surfaces"],
        serde_json::json!([{"surface": "tab-a", "root": "/project"}]),
        "no session of the service of a closed window"
    );
    sidecars.stop();
    service.join().unwrap();
}

// A retain that the service reads and does not answer waits past any time limit and fails when its connection ends
// (docs/spec/persistent-services.md#service-transport).
// contract: sidecars.retain.ends-by-its-answer-or-its-connection
#[test]
fn an_unanswered_retain_ends_with_its_connection() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("retain.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "retain-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();

    let (read, retain_read) = channel::<()>();
    // The test sends on end when the service ends the connection that carried the retain.
    let (end, ended_by_test) = channel::<()>();
    // The service sends on revived when the host connected again after the end of that connection (V5-106).
    let (revived, connected_again) = channel::<()>();
    let service = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                break;
            }
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = match request["operation"].as_str() {
                Some("hello") => {
                    serde_json::json!({"operation": "hello", "protocol": 1, "ok": true})
                }
                // The service reads the retain, does not answer it and ends the connection when the test says so.
                Some("retain") => {
                    read.send(()).unwrap();
                    ended_by_test.recv().unwrap();
                    break;
                }
                _ => continue,
            };
            writeln!(stream, "{}", reply).unwrap();
        }
        drop(reader);
        drop(stream);
        // The host connects again after it read the endpoint and checked its process, which it does with a process of its
        // own, so the check ends only after that process ended. The service ends that connection before its hello, and the
        // restart fails without starting a process.
        let (again, _) = listener.accept().unwrap();
        drop(again);
        revived.send(()).unwrap();
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::<SidecarRecorder>::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let sidecars = Arc::new(sidecars);
    let retaining = Arc::clone(&sidecars);
    let (result, retain_ended) = channel();
    std::thread::spawn(move || {
        result
            .send(retaining.retain_sessions(&[]))
            .expect("the test holds the receiver");
    });
    retain_read
        .recv()
        .expect("the service did not read the retain");
    if let Ok(early) = retain_ended.try_recv() {
        panic!("the retain ended with {early:?} while its connection was open");
    }
    end.send(()).unwrap();
    let error = retain_ended
        .recv()
        .expect("the retain thread ended without a result")
        .expect_err("a retain that the service did not answer succeeded");
    assert_eq!(
        error,
        format!("sidecar {ECHO}: retain: the service connection ended before the answer"),
        "the retain did not end with the end of its connection"
    );
    connected_again
        .recv()
        .expect("the service ended before the host connected again");
    sidecars.stop();
    service.join().unwrap();
}

// contract: sidecars.retain.rejects-after-stop
#[test]
fn persistent_retain_after_stop_sends_nothing() {
    // A retain after the stop does not attach to the service and fails with the stop. This host checks the stop and
    // sends inside one lock, so no stop intervenes between preparing the service and sending.
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("retain.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "retain-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::<SidecarRecorder>::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    sidecars.stop();
    assert_eq!(
        sidecars.retain_sessions(&[]),
        Err("sidecars are stopped".to_string())
    );
    assert!(
        matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock),
        "the stopped host connected to the service"
    );
}

// contract: sidecars.retain.skips-service-without-endpoint
#[test]
fn persistent_retain_skips_a_service_without_endpoint() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::<SidecarRecorder>::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    assert_eq!(sidecars.retain_sessions(&[]), Ok(0));
    sidecars.stop();
}

// contract: sidecars-transport.persistent.revives-a-lost-connection
#[test]
fn persistent_transport_revives_a_lost_connection_without_a_send() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("revive.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "revive-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();

    let service = thread::spawn(move || {
        let mut workers = Vec::new();
        for connection_index in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            workers.push(thread::spawn(move || {
                stream
                    .set_read_timeout(Some(Duration::from_secs(30)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
                assert_eq!(hello["operation"], "hello");
                stream
                    .write_all(
                        br#"{"operation":"hello","protocol":1,"ok":true}
"#,
                    )
                    .unwrap();
                if connection_index == 0 {
                    // The first connection returns one request and then cuts itself.
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    stream.write_all(line.as_bytes()).unwrap();
                    stream.shutdown(Shutdown::Both).unwrap();
                    return;
                }
                // The connection that was established again keeps returning requests.
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap() == 0 {
                        return;
                    }
                    stream.write_all(line.as_bytes()).unwrap();
                }
            }));
        }
        for worker in workers {
            worker.join().unwrap();
        }
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("only", "/projects/only");
    sidecars
        .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(events.recv().unwrap().surface, "s1");

    // When the connection is cut, it must be matched again without a send: the connection event is the evidence
    // (V5-106).
    let revived = events.recv().unwrap();
    assert_eq!(revived.surface, "s1");
    let notice: serde_json::Value = serde_json::from_str(revived.body.get()).unwrap();
    assert_eq!(notice["event"], "connection");
    assert_eq!(notice["connected"], true);

    // The next send passes through the connection that was established again.
    sidecars
        .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"input"}"#))
        .unwrap();
    let echoed = events.recv().unwrap();
    assert_eq!(echoed.surface, "s1");
    assert!(echoed.body.get().contains(r#""operation":"input""#));

    sidecars.stop();
    service.join().unwrap();
}

// contract: sidecars-transport.persistent.revive-failure-is-reported
#[test]
fn persistent_transport_reports_a_failed_revive_to_the_owner() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("failed-revive.sock");
    // This receiver accepts only the first connection and closes. The pid of the endpoint is this check process, so it
    // is alive, and the restart tries to connect to the same socket and is refused.
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "failed-revive-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(hello["operation"], "hello");
        stream
            .write_all(
                br#"{"operation":"hello","protocol":1,"ok":true}
"#,
            )
            .unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        stream.write_all(line.as_bytes()).unwrap();
        stream.shutdown(Shutdown::Both).unwrap();
        drop(listener);
    });

    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("only", "/projects/only");
    sidecars
        .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(events.recv().unwrap().surface, "s1");
    service.join().unwrap();

    // When the restart fails, the connection loss and its reason are reported to the surface (V5-106).
    let failure = events.recv().unwrap();
    assert_eq!(failure.surface, "s1");
    let notice: serde_json::Value = serde_json::from_str(failure.body.get()).unwrap();
    assert_eq!(notice["event"], "connection");
    assert_eq!(notice["connected"], false);
    assert!(
        notice["reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "the failure notice carries the restart reason"
    );
    sidecars.stop();
}

/// Whether a sidecar message carries the connection notice of a persistent service.
fn is_connection_notice(message: &Message) -> bool {
    serde_json::from_str::<serde_json::Value>(message.body.get())
        .is_ok_and(|body| body["event"] == "connection")
}

/// Writes the endpoint of the harness service at socket_path for this check process.
fn write_service_endpoint(service_directory: &Path, socket_path: &Path, token: &str) {
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(socket_path),
        "token": token
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
}

// contract: sidecars-transport.persistent.connection-notice-reaches-only-senders
#[test]
fn persistent_connection_notice_reaches_only_the_surfaces_that_sent() {
    let executable_directory = folder::Folder::new();
    executable_directory.fixture("stdio", "on any echo\n");
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("first.sock");
    // The first connection returns one request and ends with its listener, so the revival is refused and the next
    // send starts the connection that announces the reconnection.
    let listener = test_system::bind_listener(&socket_path).unwrap();
    write_service_endpoint(&service_directory, &socket_path, "senders-token");
    let (close, closed) = channel::<()>();
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        stream
            .write_all(
                br#"{"operation":"hello","protocol":1,"ok":true}
"#,
            )
            .unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        stream.write_all(line.as_bytes()).unwrap();
        // The connection ends only after the listener closed, so the revival is refused.
        closed.recv().unwrap();
        drop(listener);
        stream.shutdown(Shutdown::Both).unwrap();
    });

    let fixture: Files = vec![
        (
            ECHO,
            r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#.to_string(),
        ),
        (
            "@fixture/sidecar-stdio",
            r#"{"executable":"stdio","displayName":"soksak://sidecar/probe","protocol":1}"#.to_string(),
        ),
    ];
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (sender, sender_events) = owner("sender", "/projects/sender");
    let (other, other_events) = owner("other", "/projects/other");
    sidecars
        .send_as(&sender, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(sender_events.recv().unwrap().surface, "surface-1");
    sidecars
        .send_as(
            &other,
            "@fixture/sidecar-stdio",
            "surface-2",
            &raw(r#"{"operation":"open"}"#),
        )
        .unwrap();
    let echoed = other_events.recv().unwrap();
    assert_eq!(
        (echoed.sidecar.as_str(), echoed.surface.as_str()),
        ("@fixture/sidecar-stdio", "surface-2")
    );
    close.send(()).unwrap();
    service.join().unwrap();
    let failure = sender_events.recv().unwrap();
    assert!(
        failure.surface == "surface-1" && is_connection_notice(&failure),
        "the failed revival was not announced to the surface that sent: {} {}",
        failure.surface,
        failure.body.get()
    );

    // The send that connects again announces the connection before it returns.
    let revived_path = service_directory.join("revived.sock");
    let revived = test_system::bind_listener(&revived_path).unwrap();
    write_service_endpoint(&service_directory, &revived_path, "senders-token");
    let revived_service = thread::spawn(move || {
        let (mut stream, _) = revived.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        writeln!(
            stream,
            "{{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}}"
        )
        .unwrap();
        loop {
            line.clear();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            if request["operation"] == "close-owner" {
                writeln!(
                    stream,
                    "{}",
                    serde_json::json!({"operation": "closed-owner", "request": request["request"], "ok": false, "error": "test close"})
                )
                .unwrap();
                return;
            }
            stream.write_all(line.as_bytes()).unwrap();
        }
    });
    sidecars
        .send_as(&sender, ECHO, "surface-1", &raw(r#"{"operation":"input"}"#))
        .unwrap();
    let announced = (0..2)
        .map(|_| sender_events.recv().unwrap())
        .filter(|message| message.surface == "surface-1" && is_connection_notice(message))
        .count();
    assert!(
        announced == 1,
        "the surface that sent to the service received no connection notice"
    );
    while let Ok(message) = other_events.try_recv() {
        assert!(
            !is_connection_notice(&message),
            "a surface that never sent to {ECHO} received its connection notice: {} {} {}",
            message.sidecar,
            message.surface,
            message.body.get()
        );
    }
    sidecars.stop();
    revived_service.join().unwrap();
}

/// A service that answers a connection with hello, receives one request line and then writes payload. It ends when the
/// host closes the connection. If the host closes before payload is written completely, the write error is an expected
/// result.
fn expect_connection_failure(payload: Vec<u8>, reason: &str) {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("bad-line.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1, "pid": std::process::id(), "socket": test_system::endpoint_address(&socket_path), "token": "bad-line-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        stream
            .write_all(b"{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}\n")
            .unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        let mut writer = stream.try_clone().unwrap();
        thread::spawn(move || {
            let _ = writer.write_all(&payload);
        });
        // When the host closes the connection, the read ends with EOF.
        std::io::copy(&mut reader, &mut std::io::sink()).unwrap();
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, messages, failures) = failing_owner("only", "/projects/only");
    sidecars
        .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    let failure = failures
        .recv()
        .expect("no sidecar failure; the test stalled");
    assert_eq!(
        (failure.sidecar.as_str(), failure.surface.as_str()),
        (ECHO, "s1")
    );
    assert!(
        failure.reason.starts_with(reason),
        "{failure:?}, want {reason}"
    );
    assert!(
        messages.try_recv().is_err(),
        "the bad line was delivered as a message"
    );
    service.join().unwrap();
    sidecars.stop();
}

// contract: sidecars-transport.persistent.invalid-event-fails-the-connection
#[test]
fn persistent_transport_fails_the_connection_on_an_invalid_event() {
    expect_connection_failure(
        b"{\"surface\":5,\"body\":{}}\n".to_vec(),
        "invalid message: ",
    );
    expect_connection_failure(b"not json\n".to_vec(), "invalid message: ");
}

// contract: sidecars-transport.persistent.oversize-line-fails-the-connection
#[test]
fn persistent_transport_fails_the_connection_on_an_oversize_line() {
    expect_connection_failure(
        vec![b'x'; (64 << 20) + 2],
        &format!("message exceeds {} bytes", 64 << 20),
    );
}

// The start of a persistent sidecar (the service connection and hello) does not make sends to other sidecars wait. The
// service answers hello 500 ms late, and meanwhile sends go to another sidecar that is already running.
// contract: sidecars.send.start-does-not-block-other-sidecars
#[test]
fn persistent_start_does_not_delay_other_sidecars() {
    let executable_directory = folder::Folder::new();
    executable_directory.fixture("fast", "on any echo\n");
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("start.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "start-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    // The service holds its answer to hello until the send to the other sidecar returned, so a send that waits for the
    // start does not return, and the check stops at the limit of its runner.
    let (hello_seen, hello_received) = channel();
    let (release, released) = channel::<()>();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut hello = String::new();
        reader.read_line(&mut hello).unwrap();
        hello_seen.send(()).unwrap();
        released.recv().unwrap();
        writeln!(
            stream,
            "{{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}}"
        )
        .unwrap();
        // The service answers close-owner and shutdown, and the answers end the close of the stop.
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = match request["operation"].as_str() {
                Some("close-owner") => Some(
                    serde_json::json!({"operation": "closed-owner", "request": request["request"], "ok": true}),
                ),
                Some("shutdown") => Some(
                    serde_json::json!({"operation": "shutdown", "request": request["request"], "ok": true}),
                ),
                _ => None,
            };
            if let Some(reply) = reply {
                writeln!(stream, "{reply}").unwrap();
            }
            if request["operation"] == "shutdown" {
                return;
            }
            line.clear();
        }
    });

    let fixture: Files = vec![
        (
            ECHO,
            r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#.to_string(),
        ),
        (
            "@fixture/sidecar-fast",
            r#"{"executable":"fast","displayName":"soksak://sidecar/probe","protocol":1}"#.to_string(),
        ),
    ];
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("start", "/projects/start");
    sidecars
        .send_as(
            &window,
            "@fixture/sidecar-fast",
            "fast-surface",
            &raw(r#"{"data":"start"}"#),
        )
        .unwrap();
    thread::scope(|scope| {
        let service = scope.spawn(|| {
            sidecars.send_as(
                &window,
                ECHO,
                "service-surface",
                &raw(r#"{"operation":"open"}"#),
            )
        });
        hello_received.recv().unwrap();
        sidecars
            .send_as(
                &window,
                "@fixture/sidecar-fast",
                "fast-surface",
                &raw(r#"{"data":"during"}"#),
            )
            .unwrap();
        release.send(()).unwrap();
        service.join().unwrap().unwrap();
    });
    // The service answers close-owner and shutdown, which end the stop; a stop that waits past them stops at the limit of
    // the runner.
    sidecars.stop();
    server.join().unwrap();
}

// The stop waits for no start: a stop during the start of a service returns before the service answers its hello, the
// send that waited for that start fails as a send after the stop, and the start that ends later closes the connection that it
// opened (docs/spec/sidecars.md#declaration-and-startup).
// contract: sidecars.stop.waits-for-no-start
#[test]
fn the_stop_does_not_wait_for_a_start() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("stop.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "stop-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let (hello_seen, hello_received) = channel();
    let (release, released) = channel::<()>();
    let (ended, connection_ended) = channel::<()>();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut hello = String::new();
        reader.read_line(&mut hello).unwrap();
        hello_seen.send(()).unwrap();
        let _ = released.recv();
        let _ = writeln!(
            stream,
            "{{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}}"
        );
        // The start that ends after the stop closes its connection, so the service reads to the end.
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            line.clear();
        }
        ended.send(()).unwrap();
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("stop", "/projects/stop");
    let sidecars = &sidecars;
    let window = &window;
    thread::scope(|scope| {
        let start = scope.spawn(move || {
            sidecars.send_as(window, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        });
        hello_received.recv().unwrap();
        let (stopped, stop_returned) = channel();
        scope.spawn(move || {
            sidecars.stop();
            stopped.send(()).unwrap();
        });
        // The stop returns while the service has not answered its hello: its return is the event, and the hello is
        // released only after it. A stop that waits for the start never returns, and the runner reports the stop.
        stop_returned
            .recv()
            .expect("the stop ended without its return");
        release.send(()).unwrap();
        assert_eq!(
            start.join().unwrap(),
            Err("sidecars are stopped".to_string()),
            "the send that waited for the start fails as a send after the stop"
        );
    });
    // The start that ended after the stop closes its connection, which ends the read of the service.
    connection_ended
        .recv()
        .expect("the start that ended after the stop left its connection open");
    server.join().unwrap();
}

/// Sends an open request to the sidecar and returns the result of the send.
fn send_open(sidecars: &Sidecars<SidecarRecorder>, window: &SidecarRecorder) -> Result<(), String> {
    sidecars.send_as(window, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
}

/// Makes the FIFO name of the check in folder and holds a writer of it until the FIFO ends. A fixture process that reads it ends
/// at the end of the check, also when the check fails, because the end of the FIFO ends its reads.
/// The service that the creation path of a replacement starts: the sidecar fixture writes the endpoint of the service of the
/// check, then its process id, and reads the hold until the check ends it. A persistent service outlives the stop and writes to
/// its log file in the configuration folder, which Windows does not remove while a process holds it, so the check ends the
/// service and waits for its exit before its folders are removed.
struct ReplacementService {
    /// The read of the process id, which waits for the write of the service from before its start, so a writer that closes at
    /// once loses no text.
    started: thread::JoinHandle<String>,
    hold: test_system::Fifo,
}

impl ReplacementService {
    /// Installs the fixture as the program echo of folder with the endpoint that it writes.
    fn install(folder: &folder::Folder, endpoint: &serde_json::Value) -> Self {
        let started = test_system::fifo(folder.path(), "started")
            .unwrap_or_else(|error| panic!("make the FIFO started: {error}"));
        let hold = hold_pipe(folder.path(), "hold");
        folder.fixture(
            "echo",
            &format!(
                "write {endpoint}\nrecord-pid {}\nhold {}\n",
                started.path().display(),
                hold.path().display()
            ),
        );
        let started =
            thread::spawn(move || String::from_utf8(started.read_all().unwrap()).unwrap());
        ReplacementService { started, hold }
    }

    /// Reads the process id of the service, which runs until the hold ends, ends the hold and waits for the exit of the service.
    fn end(self) {
        let text = self.started.join().unwrap();
        let pid: i32 = text
            .trim()
            .parse()
            .unwrap_or_else(|error| panic!("the service wrote {text:?} as a process id: {error}"));
        drop(self.hold);
        wait_exited(pid);
    }
}

fn hold_pipe(folder: &Path, name: &str) -> test_system::Fifo {
    let mut fifo = test_system::fifo(folder, name)
        .unwrap_or_else(|error| panic!("make the FIFO {name}: {error}"));
    fifo.hold()
        .unwrap_or_else(|error| panic!("hold the FIFO {name}: {error}"));
    fifo
}

/// A service endpoint whose one connection reads the hello and does not answer it.
struct UnansweredHello {
    /// Receives when the service has read the hello.
    read: Receiver<()>,
    /// Dropping it makes the service close the connection.
    end: Sender<()>,
    server: thread::JoinHandle<()>,
}

fn unanswered_hello_service(config_directory: &Path) -> UnansweredHello {
    let service_directory = config_directory.join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("hello.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "hello-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let (read_sender, read) = channel();
    let (end, ended) = channel::<()>();
    let server = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut hello = String::new();
        reader.read_line(&mut hello).unwrap();
        read_sender.send(()).unwrap();
        // The receive ends when the check drops the sender; the connection closes with the stream.
        let _ = ended.recv();
    });
    UnansweredHello { read, end, server }
}

// A start whose service reads the hello and does not answer waits past any time limit and fails when the connection ends.
// contract: sidecars-transport.hello.ends-by-its-reply-its-connection-or-the-stop
#[test]
fn an_unanswered_hello_ends_with_its_connection() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = unanswered_hello_service(config_directory.path());
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("hello", "/projects/hello");
    let error = thread::scope(|scope| {
        let sent = scope.spawn(|| send_open(&sidecars, &window));
        service.read.recv().unwrap();
        assert!(
            !sent.is_finished(),
            "the start ended while the connection of its hello was open"
        );
        drop(service.end);
        // A start that waits past the end of its connection stops at the limit of the runner.
        sent.join().unwrap().unwrap_err()
    });
    assert_eq!(
        error,
        "sidecar @fixture/sidecar-echo: the service connection ended before the hello answer"
    );
    service.server.join().unwrap();
    sidecars.stop();
}

// A stop ends a start whose hello the service does not answer: the start fails with "sidecars are stopped" and the stop
// returns.
// contract: sidecars-transport.hello.ends-by-its-reply-its-connection-or-the-stop
#[test]
fn a_stop_ends_a_start_whose_hello_is_not_answered() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = unanswered_hello_service(config_directory.path());
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("hello", "/projects/hello");
    let error = thread::scope(|scope| {
        let sent = scope.spawn(|| send_open(&sidecars, &window));
        service.read.recv().unwrap();
        // A stop that waits for the hello does not return, and the check stops at the limit of its runner.
        sidecars.stop();
        sent.join().unwrap().unwrap_err()
    });
    assert_eq!(error, "sidecars are stopped");
    drop(service.end);
    service.server.join().unwrap();
}

// A newly started service that prints no endpoint keeps its start waiting past any time limit: a stop ends and reaps the
// service and fails the start with "sidecars are stopped".
// contract: sidecars-transport.startup.ends-by-the-line-the-exit-or-the-stop
#[test]
fn a_stop_ends_a_start_whose_service_prints_no_endpoint() {
    let executable_directory = folder::Folder::new();
    let started = test_system::fifo(executable_directory.path(), "started").unwrap();
    let hold = hold_pipe(executable_directory.path(), "hold");
    executable_directory.fixture(
        "echo",
        &format!(
            "record-pid {}\nhold {}\n",
            started.path().display(),
            hold.path().display()
        ),
    );
    let config_directory = folder::Folder::new();
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("startup", "/projects/startup");
    let (error, pid, held) = thread::scope(|scope| {
        let sent = scope.spawn(|| send_open(&sidecars, &window));
        // The read ends when the service wrote its pid.
        let pid: i32 = String::from_utf8(started.read_all().unwrap())
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        // The service runs until the stop, so the hold sees the end of this process and no later process of its identifier.
        let held = test_system::hold_process(pid).unwrap();
        assert!(
            !sent.is_finished(),
            "the start ended while the service ran without an endpoint"
        );
        // A stop that waits for the endpoint does not return, and the check stops at the limit of its runner.
        sidecars.stop();
        (sent.join().unwrap().unwrap_err(), pid, held)
    });
    assert_eq!(error, "sidecars are stopped");
    // The start reaped the service before it failed, so no process has its pid.
    assert!(held.reaped(), "the service {pid} is not reaped");
}

// contract: sidecars.protocol.reply-cids-reach-the-owner
#[test]
fn a_message_of_a_persistent_service_reaches_its_owner_with_the_identifiers_of_its_request() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("cids.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "cids-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    // The service answers hello and echoes each surface request, its cids included.
    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = if request["operation"] == "hello" {
                serde_json::json!({"operation": "hello", "protocol": 1, "ok": true}).to_string()
            } else {
                line.trim_end().to_string()
            };
            if writeln!(stream, "{reply}").is_err() {
                return;
            }
            line.clear();
        }
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let declarations = declare(&fixture, executable_directory.path());
    let sidecars = Sidecars::new(&declarations, config_directory.path().to_path_buf()).unwrap();
    let (owner, events) = owner("cids", "/projects/cids");
    sidecars
        .send_with_cids_as(
            &owner,
            ECHO,
            "surface",
            &raw(r#"{"operation":"input"}"#),
            &["view-a.1".to_string()],
        )
        .unwrap();
    assert_eq!(events.recv().unwrap().cids, ["view-a.1"]);
}

// The standard error of a newly started service accumulates in the log of the executable name in the configuration
// directory.
// contract: log.service.standard-error-goes-to-service-log
#[test]
fn persistent_service_writes_its_standard_error_to_its_log() {
    let executable_directory = folder::Folder::new();
    executable_directory.fixture("echo", "stderr service line\nexit 0\n");
    let config_directory = folder::Folder::new();
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("exit", "/projects/exit");
    send_open(&sidecars, &window).unwrap_err();
    assert_eq!(
        std::fs::read_to_string(config_directory.path().join("logs").join("echo.log")).unwrap(),
        "service line\n"
    );
}

/// Ends the service that the check made start when the check ends.
struct EndService(i32);

impl Drop for EndService {
    fn drop(&mut self) {
        if let Err(error) = test_system::kill_process(self.0) {
            eprintln!("end the service {}: {error}", self.0);
        }
    }
}

// A service that the host started is the leader of a new session. It therefore does not receive the signals of the
// process group of the application and of the terminal. The service writes its number to a file, prints an endpoint,
// and remains until the check ends it.
// contract: sidecars-transport.persistent.starts-in-new-session
#[test]
fn persistent_service_starts_in_a_new_session() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let socket_directory = folder::Folder::new();
    let socket_path = socket_directory.path().join("service.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let pid_path = executable_directory.path().join("pid");
    let display_name_path = executable_directory.path().join("display-name");
    executable_directory.fixture(
        "echo",
        &format!(
            "record-pid {}\nrecord-env SOKSAK_SIDECAR_DISPLAY_NAME {}\nendpoint {} session-token\nsleep 600\n",
            pid_path.display(),
            display_name_path.display(),
            test_system::endpoint_address(&socket_path)
        ),
    );
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("session", "/projects/session");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(hello["token"], "session-token");
        stream
            .write_all(
                br#"{"operation":"hello","protocol":1,"ok":true}
"#,
            )
            .unwrap();
        line.clear();
        reader.read_line(&mut line).unwrap();
        stream.write_all(line.as_bytes()).unwrap();
        // The stop ends the connection and sends no close-owner (docs/spec/persistent-services.md#service-transport).
        line.clear();
        assert_eq!(
            reader.read_line(&mut line).unwrap(),
            0,
            "the stop sent {line:?} instead of ending the connection"
        );
    });

    sidecars
        .send_as(&owner, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    assert_eq!(events.recv().unwrap().surface, "surface");
    let environment = std::fs::read_to_string(&display_name_path).unwrap();
    assert_ne!(
        environment, "soksak://sidecar/probe",
        "host injected the sidecar display name into the persistent child environment"
    );
    // The service wrote its number before it printed the endpoint.
    let pid: i32 = std::fs::read_to_string(&pid_path)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _end = EndService(pid);
    let own = test_system::leads_own_session(pid)
        .unwrap_or_else(|error| panic!("session of the service {pid}: {error}"));
    assert!(
        own,
        "the service {pid} runs in the session of the test, want its own session"
    );
    sidecars.stop();
    server.join().unwrap();
}

// If the service log cannot be opened, the service is not started and the start fails with the defined text.
// contract: log.service.open-failure-fails-start
#[test]
fn persistent_start_fails_when_the_service_log_cannot_open() {
    let executable_directory = folder::Folder::new();
    let started = executable_directory.path().join("started");
    executable_directory.fixture("echo", &format!("touch {}\nexit 0\n", started.display()));
    let config_directory = folder::Folder::new();
    // If logs is a file, the log directory cannot be created.
    std::fs::write(config_directory.path().join("logs"), "").unwrap();
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("exit", "/projects/exit");
    let error = send_open(&sidecars, &window).unwrap_err();
    let want = "sidecar @fixture/sidecar-echo: service log: create logs directory: ";
    assert!(
        error.starts_with(want),
        "service log failure = {error}, want prefix {want:?}"
    );
    assert!(!started.exists(), "the service started");
}

// If a newly started service ends before it prints an endpoint, the start fails with the defined text.
// contract: sidecars-transport.startup.exits-before-endpoint
#[test]
fn persistent_start_fails_when_the_service_exits_before_its_endpoint() {
    let executable_directory = folder::Folder::new();
    executable_directory.fixture("echo", "exit 0\n");
    let config_directory = folder::Folder::new();
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (window, _events) = owner("exit", "/projects/exit");
    let error = send_open(&sidecars, &window).unwrap_err();
    assert_eq!(
        error,
        "sidecar @fixture/sidecar-echo: service exited before endpoint"
    );
}

// contract: sidecars-transport.hello.reports-a-service-of-another-version
#[test]
fn a_persistent_service_of_another_version_is_reported_outdated() {
    let cases: [(Option<&str>, Vec<OutdatedSidecar>); 3] = [
        (
            Some("0.0.6"),
            vec![OutdatedSidecar {
                sidecar: ECHO.to_string(),
                running: Some("0.0.6".to_string()),
                installed: Some("0.0.7".to_string()),
                sessions: 1,
                surfaces: vec!["surface".to_string()],
            }],
        ),
        (
            None,
            vec![OutdatedSidecar {
                sidecar: ECHO.to_string(),
                running: None,
                installed: Some("0.0.7".to_string()),
                sessions: 1,
                surfaces: vec!["surface".to_string()],
            }],
        ),
        (Some("0.0.7"), vec![]),
    ];
    for (version, want) in cases {
        let executable_directory = folder::Folder::new();
        let config_directory = folder::Folder::new();
        let service_directory = config_directory.path().join("services/echo");
        std::fs::create_dir_all(&service_directory).unwrap();
        let socket_path = service_directory.join("version.sock");
        let listener = test_system::bind_listener(&socket_path).unwrap();
        let endpoint = serde_json::json!({
            "protocol": 1,
            "pid": std::process::id(),
            "socket": test_system::endpoint_address(&socket_path),
            "token": "version-token"
        });
        std::fs::write(
            service_directory.join("endpoint.json"),
            serde_json::to_vec(&endpoint).unwrap(),
        )
        .unwrap();
        // The service answers hello with the version of the case and echoes each surface request.
        let reply_version = version.map(str::to_string);
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                let request: serde_json::Value = serde_json::from_str(&line).unwrap();
                let reply = if request["operation"] == "hello" {
                    let mut answer =
                        serde_json::json!({"operation": "hello", "protocol": 1, "ok": true});
                    if let Some(version) = &reply_version {
                        answer["version"] = serde_json::json!(version);
                    }
                    answer.to_string()
                } else {
                    line.trim_end().to_string()
                };
                if writeln!(stream, "{reply}").is_err() {
                    return;
                }
                line.clear();
            }
        });
        let fixture = files(
            r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
        );
        let mut declarations = declare(&fixture, executable_directory.path());
        declarations[0].version = "0.0.7".to_string();
        let sidecars = Sidecars::new(&declarations, config_directory.path().to_path_buf()).unwrap();
        let (owner, events) = owner("version", "/projects/version");
        sidecars
            .send_as(&owner, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
            .unwrap();
        events.recv().unwrap();
        assert_eq!(sidecars.outdated(), want, "hello version {version:?}");
        sidecars.stop();
    }
}

// contract: sidecars-transport.persistent.lost-connection-writes-an-error-line
#[test]
fn a_lost_connection_is_reported_as_an_error_line() {
    use soksak_host::sidecars::connection_loss_report;
    let loss = "end: eof, waiting: 0";
    let restarted = connection_loss_report("fixture-service", &Ok(true), loss)
        .expect("a restarted connection is reported");
    assert_eq!(restarted.0, "sidecar fixture-service");
    assert!(
        restarted.1.starts_with("connection lost; restarted")
            && restarted.1.contains("(end: eof, waiting: 0)"),
        "the stored error line {:?} names how the connection ended and the requests that waited",
        restarted.1
    );
    assert_eq!(
        connection_loss_report("fixture-service", &Ok(false), loss),
        None
    );
    let failed = connection_loss_report("fixture-service", &Err("refused".to_string()), loss)
        .expect("a failed restart is reported");
    assert!(
        failed
            .1
            .starts_with("connection lost; restart failed: refused")
            && failed.1.contains("(end: eof, waiting: 0)"),
        "the stored error line {:?} names how the connection ended and the requests that waited",
        failed.1
    );
}

/// A persistent service that the host replaces: its first connection reports the old version, acknowledges
/// close-owner and shutdown and then ends; its second connection reports the installed version.
struct ReplaceService {
    /// The top-level operations that the first connection received (a message of a surface has none).
    operations: Arc<Mutex<Vec<String>>>,
    /// Receives the time of the second connection when it is accepted.
    second: Receiver<std::time::Instant>,
    /// The time at which the process of the service was ended after the shutdown answer.
    ended: Receiver<std::time::Instant>,
    /// Receives when the first connection ends, whichever side ends it.
    first_ended: Receiver<()>,
    /// The identifier of the endpoint process that stands for the service.
    process_id: u32,
    /// The endpoint process, which ends with the fixture when the fixture is dropped.
    process: Arc<Mutex<child::InputReader>>,
    /// The file where the installed service writes its process identifier.
    installed_pid_path: std::path::PathBuf,
}

impl ReplaceService {
    /// The process identifier that the installed service wrote, or None when the host started no installed service.
    fn installed_process_id(&self) -> Option<u32> {
        std::fs::read_to_string(&self.installed_pid_path)
            .ok()
            .map(|text| {
                text.trim()
                    .parse()
                    .expect("the installed service writes its process identifier")
            })
    }
}

impl Drop for ReplaceService {
    fn drop(&mut self) {
        // The installed service is a process that the host started and that outlives the sessions, so the fixture ends it.
        // SIGKILL only queues the end of the process, and the kernel releases the memory of the process before it is no
        // longer listed. waitpid returns when that exit is complete, so the process has ended when drop returns. The host
        // starts the process from this test process, so the process is a child of this process. ESRCH and ECHILD mean
        // that the process has already ended and been reaped.
        if let Some(installed) = self.installed_process_id()
            && let Err(error) =
                test_system::kill_and_reap(installed as i32, "the installed service process")
        {
            panic!("{error}");
        }
        // The process may have ended after the shutdown answer already; the end then only reaps it. The thread of the listener
        // holds the reader until the test process ends, so the end also removes the folder of its program here.
        self.process
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .end();
    }
}

fn serve_replace_service(
    config_directory: &Path,
    executable_directory: &Path,
    old: &str,
    installed: &str,
    ends_after: Duration,
    held_bytes: usize,
) -> ReplaceService {
    let service_directory = config_directory.join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("replace.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    // The endpoint names a process that stands for the service and ends after the shutdown answer. It reads its input,
    // whose write end the Child holds, so it runs until the fixture ends it and ends with the test process also when the
    // check is killed. Its output is not inherited: a process that holds the output of the test keeps the runner waiting
    // after the test ends.
    let process = child::InputReader::start();
    let process_id = process.id();
    let process = Arc::new(Mutex::new(process));
    // The executable that the host starts for the installed service announces the endpoint of this service.
    // It records its process identifier, so the check can see whether the process ends with the test.
    let installed_pid_path = executable_directory.join("installed.pid");
    // With held bytes, the installed process touches that much memory before it sleeps. Ending such a process takes the
    // time that the kernel needs to release the memory, so the process is still listed for a while after SIGKILL.
    let holder = if held_bytes == 0 {
        "sleep 20".to_string()
    } else {
        format!("hold-memory {held_bytes} 20")
    };
    folder::install_fixture(
        executable_directory,
        "echo",
        &format!(
            "record-pid {}\nendpoint {} replace-token\n{holder}\n",
            installed_pid_path.display(),
            test_system::endpoint_address(&socket_path)
        ),
    );
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": process_id,
        "socket": test_system::endpoint_address(&socket_path),
        "token": "replace-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let operations = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&operations);
    let (second_sender, second) = channel();
    let (first_ended_sender, first_ended) = channel();
    let (ended_sender, ended) = channel();
    let ending = Arc::clone(&process);
    let (old, installed) = (old.to_string(), installed.to_string());
    thread::spawn(move || {
        for index in 0.. {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let first = index == 0;
            let version = if first {
                old.clone()
            } else {
                installed.clone()
            };
            if !first {
                let _ = second_sender.send(std::time::Instant::now());
            }
            let recorded = Arc::clone(&recorded);
            let ending = Arc::clone(&ending);
            let ended_sender = ended_sender.clone();
            let first_ended_sender = first.then(|| first_ended_sender.clone());
            thread::spawn(move || {
                // The first connection reports its end whichever way the loop below returns.
                struct Ended(Option<Sender<()>>);
                impl Drop for Ended {
                    fn drop(&mut self) {
                        if let Some(sender) = &self.0 {
                            // The check stopped waiting for the end, so no one receives it.
                            let _ = sender.send(());
                        }
                    }
                }
                let _ended = Ended(first_ended_sender);
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).unwrap_or(0) > 0 {
                    let request: serde_json::Value = serde_json::from_str(&line).unwrap();
                    let operation = request["operation"].as_str().unwrap_or("").to_string();
                    if first {
                        recorded.lock().unwrap().push(operation.clone());
                    }
                    let reply = match operation.as_str() {
                        "hello" => serde_json::json!({"operation": "hello", "protocol": 1, "ok": true, "version": version}).to_string(),
                        "close-owner" => serde_json::json!({"operation": "closed-owner", "request": request["request"], "ok": true}).to_string(),
                        "shutdown" => serde_json::json!({"operation": "shutdown", "request": request["request"], "ok": true}).to_string(),
                        "retain" => serde_json::json!({"operation": "retained", "request": request["request"], "ok": true, "closed": 0}).to_string(),
                        _ => line.trim_end().to_string(),
                    };
                    if writeln!(stream, "{reply}").is_err() {
                        return;
                    }
                    if operation == "shutdown" {
                        let (ending, ended_sender) = (Arc::clone(&ending), ended_sender.clone());
                        // The process of the service ends after the answer, as that of a real service does. ends_after
                        // delays that end so that a host that does not wait for it starts the installed service first: the
                        // order of the two ends decides the check, and a host that waits for the end passes at any delay.
                        std::thread::spawn(move || {
                            std::thread::sleep(ends_after);
                            let mut process = ending.lock().unwrap();
                            let _ = process.kill();
                            let _ = process.wait();
                            let _ = ended_sender.send(std::time::Instant::now());
                        });
                        return;
                    }
                    line.clear();
                }
            });
        }
    });
    ReplaceService {
        operations,
        second,
        ended,
        first_ended,
        process_id,
        process,
        installed_pid_path,
    }
}

fn replace_sidecars(
    config_directory: &Path,
    executable_directory: &Path,
) -> Sidecars<SidecarRecorder> {
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let mut declarations = declare(&fixture, executable_directory);
    declarations[0].version = "0.0.7".to_string();
    declarations[0].dependents = vec!["probe".to_string()];
    Sidecars::new(&declarations, config_directory.to_path_buf()).unwrap()
}

/// One surface of a layout of the plugin that lists the sidecar of the replace fixture.
fn layout_surface(surface: &str) -> RetainedSurface {
    RetainedSurface {
        surface: surface.to_string(),
        root: "/projects/replace".to_string(),
        plugin: "probe".to_string(),
    }
}

/// Checks that the service keeps running after the calls that may replace it returned: each such call records the
/// replacement that it decides before it returns, and a replacement sends close-owner only after that record, so no
/// record and no close-owner mean that no replacement runs.
fn assert_no_replacement(service: &ReplaceService, sidecars: &Sidecars<SidecarRecorder>) {
    let replacing = sidecars.replacing();
    assert!(replacing.is_empty(), "the host replaces {replacing:?}");
    let operations = service.operations.lock().unwrap().clone();
    assert!(
        !operations
            .iter()
            .any(|item| item == "close-owner" || item == "shutdown"),
        "the service with a session that a layout holds received {operations:?}"
    );
}

// contract: sidecars-transport.replace.replaces-an-outdated-service
#[test]
fn an_outdated_service_is_replaced() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    assert_eq!(
        sidecars.outdated(),
        vec![OutdatedSidecar {
            sidecar: ECHO.to_string(),
            running: Some("0.0.6".to_string()),
            installed: Some("0.0.7".to_string()),
            sessions: 1,
            surfaces: vec!["surface-1".to_string()],
        }]
    );
    sidecars.replace(ECHO).unwrap();
    // The surface that sent to the sidecar receives the connection notice of the new service.
    let notice = events.recv().unwrap();
    assert_eq!(notice.surface, "surface-1");
    let event: serde_json::Value = serde_json::from_str(notice.body.get()).unwrap();
    assert_eq!(
        (event["event"].as_str(), event["connected"].as_bool()),
        (Some("connection"), Some(true))
    );
    service.second.recv().unwrap();
    assert!(sidecars.outdated().is_empty());
    assert_eq!(
        *service.operations.lock().unwrap(),
        ["hello", "", "close-owner", "shutdown"]
    );
    sidecars.stop();
}

// contract: sidecars-transport.replace.refuses-a-service-that-is-not-outdated
#[test]
fn a_service_that_is_not_outdated_is_not_replaced() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.7",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let error = sidecars.replace(ECHO).unwrap_err();
    assert!(error.contains(ECHO), "{error}");
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    let error = sidecars.replace(ECHO).unwrap_err();
    assert!(error.contains(ECHO), "{error}");
    assert_eq!(*service.operations.lock().unwrap(), ["hello", ""]);
    sidecars.stop();
}

// contract: sidecars-transport.replace.ends-a-service-of-an-undeclared-sidecar
#[test]
fn a_service_of_an_undeclared_sidecar_is_ended() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.7",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    sidecars.declare(&[]).unwrap();
    assert_eq!(
        serde_json::to_string(&sidecars.outdated()).unwrap(),
        format!(
            r#"[{{"sidecar":"{ECHO}","running":"0.0.7","installed":null,"sessions":1,"surfaces":["surface-1"]}}]"#
        )
    );
    sidecars.replace(ECHO).unwrap();
    let notice = events.recv().unwrap();
    assert_eq!(notice.surface, "surface-1");
    let event: serde_json::Value = serde_json::from_str(notice.body.get()).unwrap();
    assert_eq!(
        (event["event"].as_str(), event["connected"].as_bool()),
        (Some("connection"), Some(false)),
        "{event}"
    );
    let reason = event["reason"].as_str().unwrap_or_default(); // default: a notice without a reason fails below
    assert!(
        reason.contains(&format!("sidecar {ECHO} is not declared")),
        "{reason}"
    );
    assert!(sidecars.outdated().is_empty());
    assert_eq!(
        *service.operations.lock().unwrap(),
        ["hello", "", "close-owner", "shutdown"]
    );
    assert!(
        !service.installed_pid_path.exists(),
        "the host started an executable for the undeclared sidecar"
    );
    sidecars.stop();
}

// contract: sidecars-transport.replace.runs-when-sessions-reach-zero
#[test]
fn an_outdated_service_is_replaced_when_its_sessions_end() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    sidecars.retain_sessions(&[]).unwrap();
    service.second.recv().unwrap();
    let operations = service.operations.lock().unwrap().clone();
    assert_eq!(
        &operations[operations.len() - 2..],
        ["close-owner", "shutdown"]
    );
    sidecars.stop();
}

// contract: sidecars-transport.replace.keeps-a-service-that-a-layout-holds
#[test]
fn an_outdated_service_keeps_a_surface_that_a_layout_holds() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let hidden = layout_surface("space-b/left/probe.section");
    sidecars
        .retain_sessions(&[layout_surface("surface-1"), hidden.clone()])
        .unwrap();
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    sidecars.retain(&owner, &|_| false).unwrap();
    // The hidden section has not sent in this process, so only the layout says that its session is recoverable.
    let layout = [hidden];
    sidecars.retain_sessions(&layout).unwrap();
    // A close of any other surface asks for the replacement as well.
    sidecars
        .native_views_removed(&owner, &["tab-of-another-plugin".to_string()].into())
        .unwrap();
    assert_no_replacement(&service, &sidecars);
    assert_eq!(sidecars.outdated()[0].sessions, 1);
    assert_eq!(
        sidecars.outdated()[0].surfaces,
        vec!["space-b/left/probe.section".to_string()]
    );
    // A layout surface leaves the count and the service is replaced.
    sidecars.retain_sessions(&[]).unwrap();
    service.second.recv().unwrap();
    let operations = service.operations.lock().unwrap().clone();
    assert_eq!(
        &operations[operations.len() - 2..],
        ["close-owner", "shutdown"]
    );
    sidecars.stop();
}

// contract: sidecars-transport.replace.counts-the-surfaces-of-a-removed-plugin
#[test]
fn the_removal_of_the_plugin_of_a_service_keeps_the_sessions_of_its_layout_surfaces() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.7",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let layout = [layout_surface("space-b/left/probe.section")];
    sidecars.retain_sessions(&layout).unwrap();
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    sidecars.retain(&owner, &|_| false).unwrap();
    // The removal of probe leaves the sidecar undeclared, and the layouts still hold the section of probe, whose session the
    // service may hold.
    sidecars.declare(&[]).unwrap();
    sidecars.retain_sessions(&layout).unwrap();
    assert_no_replacement(&service, &sidecars);
    assert_eq!(
        serde_json::to_string(&sidecars.outdated()).unwrap(),
        format!(
            r#"[{{"sidecar":"{ECHO}","running":"0.0.7","installed":null,"sessions":1,"surfaces":["space-b/left/probe.section"]}}]"#
        )
    );
    sidecars.stop();
}

// contract: sidecars-transport.replace.counts-the-surfaces-of-the-plugins-of-the-sidecar
#[test]
fn a_layout_surface_of_another_plugin_does_not_hold_an_outdated_service() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let mut other = layout_surface("tab-other");
    other.plugin = "other".to_string();
    sidecars.retain_sessions(&[other]).unwrap();
    service.second.recv().unwrap();
    let operations = service.operations.lock().unwrap().clone();
    assert_eq!(
        &operations[operations.len() - 2..],
        ["close-owner", "shutdown"]
    );
    sidecars.stop();
}

// contract: sidecars-transport.replace.waits-for-the-first-layout-list
#[test]
fn an_outdated_service_waits_for_the_first_layout_list() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    sidecars.retain(&owner, &|_| false).unwrap();
    // The close decided before it returned, and it records each replacement that it decides.
    let replacing = sidecars.replacing();
    assert!(
        replacing.is_empty(),
        "the host replaces {replacing:?} before the first layout list"
    );
    let operations = service.operations.lock().unwrap().clone();
    assert!(
        !operations
            .iter()
            .any(|item| item == "close-owner" || item == "shutdown"),
        "the service before the first layout list received {operations:?}"
    );
    sidecars.stop();
}

// contract: sidecars-transport.replace.waits-for-the-end-of-the-service-process
#[test]
fn a_replaced_service_starts_after_the_end_of_its_process() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.7",
        Duration::from_millis(300),
        1 << 30,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    sidecars.replace(ECHO).unwrap();
    let second = service.second.recv().unwrap();
    let ended = service.ended.recv().unwrap();
    assert!(
        second > ended,
        "the installed service started {:?} before its predecessor ended",
        ended.saturating_duration_since(second)
    );
    sidecars.stop();
    // The installed service is a process the host started, and it ends with the test: the drop of the fixture kills it
    // and returns when waitpid returned its end. A process that outlives the test keeps the output of the test open, so
    // the runner waits for it to end.
    service
        .installed_process_id()
        .expect("the installed service started");
    drop(service);
}

// contract: sidecars-transport.hello.client-is-the-configuration-directory
#[test]
fn the_hello_carries_the_configuration_directory_as_client() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("client.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "client-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let (hello_sender, hello) = channel();
    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = if request["operation"] == "hello" {
                let _ = hello_sender.send(request.clone());
                serde_json::json!({"operation": "hello", "protocol": 1, "ok": true}).to_string()
            } else {
                line.trim_end().to_string()
            };
            if writeln!(stream, "{reply}").is_err() {
                return;
            }
            line.clear();
        }
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let declarations = declare(&fixture, executable_directory.path());
    let sidecars = Sidecars::new(&declarations, config_directory.path().to_path_buf()).unwrap();
    let (owner, events) = owner("client", "/projects/client");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    let request = hello.recv().unwrap();
    // The configuration directory is the host-resolved one, with symlinks resolved (docs/spec/performance-trace.md).
    let resolved = dunce::canonicalize(config_directory.path()).unwrap();
    assert_eq!(
        request["client"].as_str(),
        resolved.to_str(),
        "the hello names the configuration directory of the application"
    );
    sidecars.stop();
}

// contract: sidecars-transport.hello.silence-keeps-the-connection
// The host reads a connection without a deadline: a service may stay silent after its hello answer, and what it sends then
// arrives.
#[test]
fn a_persistent_connection_has_no_deadline_after_its_hello() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("silence.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&serde_json::json!({
            "protocol": 1,
            "pid": std::process::id(),
            "socket": test_system::endpoint_address(&socket_path),
            "token": "silence-token"
        }))
        .unwrap(),
    )
    .unwrap();
    // The service holds each echo until the check ends its silence.
    let (end_silence, silence) = channel::<()>();
    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = if request["operation"] == "hello" {
                serde_json::json!({"operation": "hello", "protocol": 1, "ok": true}).to_string()
            } else {
                // The receive ends when the check sends or drops the sender.
                let _ = silence.recv();
                line.trim_end().to_string()
            };
            if writeln!(stream, "{reply}").is_err() {
                return;
            }
            line.clear();
        }
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("silence", "/projects/silence");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    if let Ok(early) = events.try_recv() {
        panic!(
            "a message of {} arrived while the service was silent",
            early.surface
        );
    }
    end_silence.send(()).unwrap();
    events.recv().unwrap();
    drop(end_silence);
    sidecars.stop();
}

// contract: sidecars-transport.stop.leaves-the-close-of-a-replacement-to-the-replacement
#[test]
fn stop_does_not_close_the_owner_again_while_a_replacement_closes_it() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("replacing.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&serde_json::json!({
            "protocol": 1,
            "pid": std::process::id(),
            "socket": test_system::endpoint_address(&socket_path),
            "token": "replacing-token"
        }))
        .unwrap(),
    )
    .unwrap();

    // The service reads every line at once and answers close-owner and shutdown only when the check releases the
    // answers, so a replacement is in progress while the application stops.
    let (seen_sender, seen) = channel::<String>();
    let (release, released) = channel::<()>();
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (requests_sender, requests) = channel::<serde_json::Value>();
        let writer = thread::spawn(move || {
            released.recv().unwrap();
            while let Ok(request) = requests.recv() {
                let operation = request["operation"].as_str().unwrap_or("");
                let reply = match operation {
                    "close-owner" => {
                        serde_json::json!({"operation": "closed-owner", "request": request["request"], "ok": true})
                    }
                    "shutdown" => {
                        serde_json::json!({"operation": "shutdown", "request": request["request"], "ok": true})
                    }
                    _ => continue,
                };
                if writeln!(stream, "{reply}").is_err() {
                    return;
                }
                if operation == "shutdown" {
                    return;
                }
            }
        });
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let operation = request["operation"].as_str().unwrap_or("").to_string();
            if operation == "hello" {
                // The version differs from the installed one, so the service is outdated.
                let reply = serde_json::json!({"operation": "hello", "protocol": 1, "ok": true, "version": "0.0.6"});
                writeln!(reader.get_mut(), "{reply}").unwrap();
            }
            seen_sender.send(operation.clone()).unwrap();
            if operation == "close-owner" || operation == "shutdown" {
                requests_sender.send(request).unwrap();
            }
            line.clear();
        }
        drop(requests_sender);
        writer.join().unwrap();
    });
    let sidecars = Arc::new(replace_sidecars(
        config_directory.path(),
        executable_directory.path(),
    ));
    let (owner, _events) = owner("replacing", "/projects/replacing");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    // The service sends no message to the owner, so the check does not wait for one: the loop below waits until the
    // service has read the close-owner of the replacement.
    let replacing = {
        let sidecars = Arc::clone(&sidecars);
        thread::spawn(move || sidecars.replace(ECHO))
    };
    // The replacement has sent its close-owner when the service has read it.
    loop {
        if seen.recv().unwrap() == "close-owner" {
            break;
        }
    }
    let stopping = {
        let sidecars = Arc::clone(&sidecars);
        thread::spawn(move || sidecars.stop())
    };
    release.send(()).unwrap();
    stopping.join().unwrap();
    // The stop ends the connection: the replacement succeeds when its shutdown was answered first, and fails otherwise.
    if let Err(error) = replacing.join().unwrap() {
        eprintln!("the replacement ended with: {error}");
    }
    service.join().unwrap();
    // The stop leaves the close of the owner to the replacement: of the lines that the service read after the first
    // close-owner until its connection ended, none is a second close-owner. The service thread held the sender, so the
    // iteration ends with it.
    let later: Vec<String> = seen.iter().collect();
    assert!(
        !later.iter().any(|operation| operation == "close-owner"),
        "the stop closed the owner again while the replacement closed it: {later:?}"
    );
}

// The quit stop ends the connection of a persistent service and sends it no close-owner and no shutdown, so the service
// keeps its sessions for the application that starts next (docs/spec/persistent-services.md#service-transport).
// contract: sidecars-transport.stop.keeps-the-sessions-of-a-persistent-service
#[test]
fn the_quit_stop_keeps_the_sessions_of_a_persistent_service() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.7",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let (owner, events) = owner("quit-stop", "/projects/quit-stop");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    let (end, ended) = channel::<()>();
    if !sidecars.quit_stop(move || end.send(()).unwrap()) {
        // A stop that waits for an answer of the service does not end, and the check stops at the limit of its runner.
        ended.recv().unwrap();
    }
    // The connection ends, which is the only thing that the service learns, and the sessions of the service stay.
    service.first_ended.recv().unwrap();
    let operations = service.operations.lock().unwrap().clone();
    assert!(
        !operations
            .iter()
            .any(|operation| operation == "close-owner" || operation == "shutdown"),
        "the quit stop sent to the service: {operations:?}"
    );
    // The stop of the exit after the quit stop does nothing more to the service.
    sidecars.stop();
    let operations = service.operations.lock().unwrap().clone();
    assert!(
        !operations
            .iter()
            .any(|operation| operation == "close-owner" || operation == "shutdown"),
        "the stop after the quit stop sent to the service: {operations:?}"
    );
    // The endpoint process of the fixture ends with the test. A process that outlives the test keeps the output of
    // the test open, so the runner waits for it to end.
    let process_id = service.process_id;
    drop(service);
    assert!(
        !process_is_alive(process_id),
        "the endpoint process {process_id} of the fixture outlived the test"
    );
}

/// Whether a process of this identifier exists, which signal 0 checks without sending a signal.
fn process_is_alive(process_id: u32) -> bool {
    test_system::process_exists(process_id as i32)
}

// contract: sidecars-transport.persistent.connection-events
#[test]
fn persistent_connections_are_recorded_as_events() {
    // The writer of the records is shared by the process, so the scenario runs in a child process that nothing else writes in.
    if let Some(config) = std::env::var_os("SOKSAK_CONNECTION_EVENTS_CHILD") {
        let executable_directory = folder::Folder::new();
        let config_directory = folder::Folder::new();
        let service_directory = config_directory.path().join("services/echo");
        std::fs::create_dir_all(&service_directory).unwrap();
        let socket_path = service_directory.join("events.sock");
        let listener = test_system::bind_listener(&socket_path).unwrap();
        std::fs::write(
            service_directory.join("endpoint.json"),
            serde_json::to_vec(&serde_json::json!({
                "protocol": 1, "pid": std::process::id(), "socket": test_system::endpoint_address(&socket_path), "token": "events-token"
            }))
            .unwrap(),
        )
        .unwrap();
        // The first connection answers one request and closes; the second stays open.
        let service = thread::spawn(move || {
            let mut workers = Vec::new();
            for index in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                workers.push(thread::spawn(move || {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(30)))
                        .unwrap();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    stream
                        .write_all(b"{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}\n")
                        .unwrap();
                    loop {
                        line.clear();
                        if reader.read_line(&mut line).unwrap() == 0 {
                            return;
                        }
                        stream.write_all(line.as_bytes()).unwrap();
                        if index == 0 {
                            stream.shutdown(Shutdown::Both).unwrap();
                            return;
                        }
                    }
                }));
            }
            for worker in workers {
                worker.join().unwrap();
            }
        });
        let writer = records::start_writer(Path::new(&config));
        soksak_host::performance::command(serde_json::json!({"action": "on"})).unwrap();
        records::wait_for_first_sample(Path::new(&config), &writer);
        let fixture = files(
            r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
        );
        let sidecars = Sidecars::new(
            &declare(&fixture, executable_directory.path()),
            config_directory.path().to_path_buf(),
        )
        .unwrap();
        let (owner, events) = owner("only", "/projects/only");
        sidecars
            .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
            .unwrap();
        events.recv().unwrap(); // the echo
        events.recv().unwrap(); // the notice of the reconnection
        // The sampler names the service while it is connected and not after the connection ended.
        soksak_host::performance::sample();
        sidecars.stop();
        // The stop ends after the reader handled the end of the connection, so its disconnect is recorded when stop returns.
        writer.flush().unwrap();
        let stopped = records::read_events(&records::event_log_path(Path::new(&config)))
            .into_iter()
            .filter(|event| {
                event["event"] == "host.sidecar.disconnect"
                    && event["fields"]["name"] == ECHO
                    && event["fields"]["stopping"] == true
            })
            .count();
        assert_eq!(
            stopped, 1,
            "disconnects of the stop recorded when stop returned"
        );
        soksak_host::performance::sample();
        service.join().unwrap();
        soksak_host::performance::command(serde_json::json!({"action": "off"})).unwrap();
        writer.flush().unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "persistent_connections_are_recorded_as_events",
            "--nocapture",
        ])
        .env("SOKSAK_CONNECTION_EVENTS_CHILD", config.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "the child check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let seen: Vec<String> = records::read_events(&records::event_log_path(config.path()))
        .into_iter()
        .filter(|event| {
            matches!(
                event["event"].as_str(),
                Some("host.sidecar.connect" | "host.sidecar.disconnect")
            )
        })
        .map(|event| {
            assert_eq!(event["fields"]["name"], ECHO);
            format!(
                "{} {}",
                event["event"].as_str().unwrap(),
                event["fields"]["stopping"]
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            "host.sidecar.connect null",
            "host.sidecar.disconnect false",
            "host.sidecar.connect null",
            "host.sidecar.disconnect true"
        ]
    );
    // One sample while the service is connected names it; the sample after the connection ended does not.
    let sampled = records::read_events(&records::event_log_path(config.path()))
        .into_iter()
        .filter(|event| event["event"] == "host.sampler.memory" && event["fields"]["name"] == ECHO)
        .count();
    assert_eq!(sampled, 1, "samples that name the service");
}

// contract: sidecars.lifetime.first-output-after-spawn-is-recorded
#[test]
fn persistent_spawned_service_first_answer_after_spawn_is_recorded() {
    // The writer of the records is shared by the process, so the scenario runs in a child process that nothing else writes in.
    if let Some(config) = std::env::var_os("SOKSAK_READY_PERSISTENT_CHILD") {
        let executable_directory = folder::Folder::new();
        let config_directory = folder::Folder::new();
        let service_directory = config_directory.path().join("services/service");
        std::fs::create_dir_all(&service_directory).unwrap();
        let socket_path = service_directory.join("ready.sock");
        let listener = test_system::bind_listener(&socket_path).unwrap();
        // The service that the host spawns prints its endpoint, records its process id and ends; the listener of this check serves it.
        let pid_path = executable_directory.path().join("pid");
        executable_directory.fixture(
            "service",
            &format!(
                "record-pid {}\nendpoint {} ready-token\nexit 0\n",
                pid_path.display(),
                test_system::endpoint_address(&socket_path)
            ),
        );
        let service = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(30)))
                .unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            stream
                .write_all(b"{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}\n")
                .unwrap();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 {
                    return;
                }
                stream.write_all(line.as_bytes()).unwrap();
            }
        });
        let writer = records::start_writer(Path::new(&config));
        let fixture = files(
            r#"{"executable":"service","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
        );
        let sidecars = Sidecars::new(
            &declare(&fixture, executable_directory.path()),
            config_directory.path().to_path_buf(),
        )
        .unwrap();
        let (owner, events) = owner("only", "/projects/only");
        sidecars
            .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
            .unwrap();
        events.recv().unwrap(); // the echo
        sidecars.stop();
        service.join().unwrap();
        writer.flush().unwrap();
        let pid: i64 = std::fs::read_to_string(&pid_path)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let records_of_the_run = records::read_events(writer.path());
        soksak_host::event_record::use_host_event_log(None);
        let first = records_of_the_run
            .iter()
            .find(|record| record["event"] == "host.sidecar.first_output")
            .expect("the first answer after the spawn of the service was not recorded");
        assert_eq!(first["level"], "info");
        assert_eq!(first["fields"]["name"], ECHO);
        assert_eq!(first["fields"]["pid"].as_i64(), Some(pid));
        assert!(
            first["fields"]["ms"].as_f64().is_some_and(|ms| ms >= 0.0),
            "ms = {}, want a number of milliseconds from the spawn",
            first["fields"]["ms"]
        );
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "persistent_spawned_service_first_answer_after_spawn_is_recorded",
            "--nocapture",
        ])
        .env("SOKSAK_READY_PERSISTENT_CHILD", config.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "the child check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A clock that a restart-limit check moves. Its time is the base plus the offset that the check set.
#[derive(Clone)]
struct RestartClock {
    base: std::time::Instant,
    offset: Arc<Mutex<Duration>>,
}

impl RestartClock {
    fn new() -> Self {
        Self {
            base: std::time::Instant::now(),
            offset: Arc::new(Mutex::new(Duration::ZERO)),
        }
    }

    fn set(&self, offset: Duration) {
        *self.offset.lock().unwrap() = offset;
    }

    fn read(&self) -> std::time::Instant {
        self.base + *self.offset.lock().unwrap()
    }
}

/// Waits for the next message of the window and checks that it is the connection notice of surface with connected and,
/// for a failed connection, reason.
fn require_connection_notice(
    messages: &Receiver<Message>,
    surface: &str,
    connected: bool,
    reason: Option<&str>,
) {
    let message = messages
        .recv()
        .expect("no sidecar message; the test stalled");
    let notice: serde_json::Value = serde_json::from_str(message.body.get()).unwrap();
    assert!(
        message.surface == surface
            && notice["event"] == "connection"
            && notice["connected"] == connected
            && notice["reason"].as_str() == reason,
        "notice of {} = {notice}, want the connection notice of {surface} with connected {connected} and reason {reason:?}",
        message.surface
    );
}

/// Writes the endpoint of the service fixture at socket with the process id pid.
fn write_restart_endpoint(service_directory: &Path, socket: &Path, pid: u32) {
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&serde_json::json!({
            "protocol": 1, "pid": pid, "socket": test_system::endpoint_address(socket), "token": "restart-token"
        }))
        .unwrap(),
    )
    .unwrap();
}

/// The number of times the service fixture ran, from the lines it appends to runs.
fn service_runs(runs: &Path) -> usize {
    match std::fs::read_to_string(runs) {
        Ok(text) => text.lines().count(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => panic!("read {}: {error}", runs.display()),
    }
}

// The restart limit counts the failures of a persistent service (docs/spec/persistent-services.md#service-transport): three
// failed starts that sends ran and the end of the service process that a revival finds are four failures, and a revival
// that reattaches the live service counts none. The fourth failure stops the restarts before the revival spawns; a
// refused send gets the connection notice, and the open of a surface of a dependent plugin clears the stop.
// contract: sidecars.restart.persistent-service-end-stops-before-the-spawn, sidecars.restart.persistent-refused-send-gets-the-connection-notice
#[test]
fn a_persistent_service_end_stops_the_restarts_before_the_spawn() {
    // The writer of the records is shared by the process, so the scenario runs in a child process that nothing else writes in.
    if let Some(config) = std::env::var_os("SOKSAK_PERSISTENT_RESTART_CHILD") {
        let writer = records::start_writer(Path::new(&config));
        let _trace = records::trace_on();
        let executable_directory = folder::Folder::new();
        let runs = executable_directory.path().join("runs");
        executable_directory.fixture("echo", &format!("append {} run\nexit 0\n", runs.display()));
        let config_directory = folder::Folder::new();
        let fixture = files(
            r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
        );
        let mut declarations = declare(&fixture, executable_directory.path());
        declarations[0].dependents = vec!["plugin-a".to_string()];
        let clock = RestartClock::new();
        let clock_of_sidecars = clock.clone();
        let sidecars = Sidecars::new(&declarations, config_directory.path().to_path_buf())
            .unwrap()
            .with_clock(move || clock_of_sidecars.read());
        let (owner, messages, failures) = failing_owner("only", "/projects/only");
        let send = |surface: &str, seconds: u64| {
            clock.set(Duration::from_secs(seconds));
            sidecars.send_as(&owner, ECHO, surface, &raw(r#"{"operation":"open"}"#))
        };
        let exited = format!("sidecar {ECHO}: service exited before endpoint");
        for seconds in [0, 10, 20] {
            assert_eq!(
                send("s1", seconds),
                Err(exited.clone()),
                "send at {seconds}s"
            );
        }

        // A live service: its first connection echoes one request and ends, and the second ends when cut is sent.
        let service_directory = config_directory.path().join("services/echo");
        let socket_path = service_directory.join("restart.sock");
        let listener = test_system::bind_listener(&socket_path).unwrap();
        write_restart_endpoint(&service_directory, &socket_path, std::process::id());
        let (cut, cut_received) = channel::<()>();
        let service = thread::spawn(move || {
            for index in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                stream
                    .write_all(b"{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}\n")
                    .unwrap();
                if index == 1 {
                    let _ = cut_received.recv();
                } else {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    stream.write_all(line.as_bytes()).unwrap();
                }
                stream.shutdown(Shutdown::Both).unwrap();
            }
        });
        send("s1", 30).unwrap();
        messages.recv().unwrap(); // the echo of the open request
        // The first connection ended and the revival reattached the live service: no failure is counted.
        require_connection_notice(&messages, "s1", true, None);

        // The service process ends: its endpoint names a process that no longer exists. The revival counts the fourth
        // failure and stops before it spawns the service.
        let dead = child::ended_pid();
        write_restart_endpoint(&service_directory, &socket_path, dead);
        clock.set(Duration::from_secs(40));
        cut.send(()).unwrap();
        service.join().unwrap();
        require_connection_notice(&messages, "s1", false, Some("restart limit"));
        assert_eq!(
            service_runs(&runs),
            3,
            "the stopped revival spawned the service"
        );

        // While the service is stopped, a send is refused with the connection notice and no sidecar failure.
        assert_eq!(
            send("s1", 50),
            Err(format!("sidecar {ECHO}: restart limit")),
            "send while stopped"
        );
        require_connection_notice(&messages, "s1", false, Some("restart limit"));
        if let Ok(failure) = failures.try_recv() {
            panic!("the refused send delivered a sidecar failure: {failure:?}");
        }
        assert_eq!(
            service_runs(&runs),
            3,
            "the refused send spawned the service"
        );

        // The open of a surface of a plugin that lists the sidecar clears the stop: the next send runs the creation path.
        sidecars.surface_opened("plugin-a", "s2");
        assert_eq!(send("s2", 60), Err(exited.clone()), "send after the reset");
        assert_eq!(
            service_runs(&runs),
            4,
            "the send after the reset spawned the service"
        );
        sidecars.stop();
        writer.flush().unwrap();
        return;
    }
    let config = folder::Folder::new();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "a_persistent_service_end_stops_the_restarts_before_the_spawn",
            "--nocapture",
        ])
        .env("SOKSAK_PERSISTENT_RESTART_CHILD", config.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "the child check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let events = records::read_events(&records::event_log_path(config.path()));
    let text = records::text_of(&events);
    assert_eq!(
        text.matches(&format!(
            "sidecar {ECHO}: restart limit: 4 failures within 300 s\n"
        ))
        .count(),
        1,
        "restart-limit lines in {text}"
    );
    assert!(
        text.contains(&format!(
            "sidecar {ECHO}: restart limit: request for s1 refused\n"
        )),
        "the log has no refusal line: {text}"
    );
    let stops: Vec<_> = events
        .iter()
        .filter(|event| event["event"] == "host.sidecar.restart-limit")
        .collect();
    assert!(
        stops.len() == 1 && stops[0]["level"] == "error" && stops[0]["fields"]["sidecar"] == ECHO,
        "restart-limit events = {stops:?}"
    );
    let resets: Vec<_> = events
        .iter()
        .filter(|event| event["event"] == "host.trace.sidecar.restart-reset")
        .collect();
    assert!(
        resets.len() == 1
            && resets[0]["fields"]["sidecar"] == ECHO
            && resets[0]["fields"]["surface"] == "s2",
        "restart-reset events = {resets:?}"
    );
}

// A connection that the reader ends for a protocol violation is a failure of the persistent service, so the fourth
// violation within 300 seconds stops the restarts (docs/spec/persistent-services.md#service-transport).
// contract: sidecars.restart.persistent-violation-counts
#[test]
fn persistent_protocol_violations_stop_the_restarts() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("violations.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    write_restart_endpoint(&service_directory, &socket_path, std::process::id());
    // Each of four connections answers hello, receives one request and answers it with a line that is not JSON.
    let service = thread::spawn(move || {
        for _ in 0..4 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            stream
                .write_all(b"{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}\n")
                .unwrap();
            line.clear();
            reader.read_line(&mut line).unwrap();
            stream.write_all(b"not json\n").unwrap();
            // When the host closes the connection, the read ends with EOF.
            std::io::copy(&mut reader, &mut std::io::sink()).unwrap();
        }
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let clock = RestartClock::new();
    let clock_of_sidecars = clock.clone();
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap()
    .with_clock(move || clock_of_sidecars.read());
    let (owner, _messages, failures) = failing_owner("only", "/projects/only");
    for seconds in [0, 10, 20, 30] {
        clock.set(Duration::from_secs(seconds));
        sidecars
            .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
            .unwrap();
        let failure = failures
            .recv()
            .expect("no sidecar failure; the test stalled");
        assert!(
            failure.reason.starts_with("invalid message: "),
            "failure at {seconds}s = {failure:?}"
        );
    }
    service.join().unwrap();
    clock.set(Duration::from_secs(40));
    assert_eq!(
        sidecars.send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#)),
        Err(format!("sidecar {ECHO}: restart limit")),
        "send at 40s"
    );
    sidecars.stop();
}

// contract: images.detach.ack-consumed
#[test]
fn image_detach_acknowledgements_are_not_delivered_as_surface_messages() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    // The program answers the one request of the check with the acknowledgement and then an event, and drops the lines after it.
    executable_directory.fixture(
        "echo",
        "skip-line\nwrite {\"surface\":\"surface-1\",\"body\":{\"image\":{\"detached\":{\"request\":\"detach-1\",\"name\":\"region\",\"generation\":1,\"ok\":true,\"result\":\"detached\"}}}}\nwrite {\"surface\":\"surface-1\",\"body\":{\"event\":\"after-detach\"}}\non any drop\n",
    );
    let fixture =
        files(r#"{"executable":"echo","protocol":1,"displayName":"soksak://sidecar/probe"}"#);
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("image-detach", "/projects/image-detach");

    sidecars
        .send_as(
            &owner,
            ECHO,
            "surface-1",
            &raw(r#"{"image":{"detach":{"request":"detach-1","name":"region","generation":1}}}"#),
        )
        .unwrap();

    let event = events.recv().unwrap();
    let body: serde_json::Value = serde_json::from_str(event.body.get()).unwrap();
    assert_eq!(
        body["event"], "after-detach",
        "the native image detach acknowledgement is consumed by the host"
    );
    sidecars.stop();
}

// A page reload sends the detach of each captured image and returns without its acknowledgement: the service echoes each
// line and never acknowledges, so a reload that waited for the acknowledgement would fail with a timeout.
// contract: images.reload.start-sends-detach-without-waiting
#[test]
fn a_page_reload_returns_before_the_image_detach_acknowledgement() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("detach.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "detach-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    let service = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let hello: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(hello["token"], "detach-token");
        stream
            .write_all(b"{\"operation\":\"hello\",\"protocol\":1,\"ok\":true}\n")
            .unwrap();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            if request["operation"] == "close-owner" {
                let reply = serde_json::json!({
                    "operation": "closed-owner",
                    "request": request["request"],
                    "ok": true
                });
                writeln!(stream, "{reply}").unwrap();
                return;
            }
            stream.write_all(line.as_bytes()).unwrap();
        }
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let sidecars = Sidecars::new(
        &declare(&fixture, executable_directory.path()),
        config_directory.path().to_path_buf(),
    )
    .unwrap();
    let (owner, events) = owner("first", "/projects/first");
    sidecars
        .send_as(&owner, ECHO, "s1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    let opened = events.recv().unwrap();
    assert!(opened.body.get().contains("open"), "{}", opened.body.get());

    let target = soksak_host::images::DetachTarget {
        surface: "s1".to_string(),
        name: "image-a".to_string(),
        sidecar: ECHO.to_string(),
        generation: 1,
    };
    let reloaded = soksak_host::windows::reload_surface_sidecars(
        &sidecars,
        &owner,
        &soksak_host::images::Images::default(),
        vec![target],
        Arc::new(|_| {}),
    );
    assert_eq!(
        reloaded,
        Ok(()),
        "the reload waited for the image detach acknowledgement"
    );
    let detach = events.recv().unwrap();
    assert!(
        detach.body.get().contains(r#""detach""#) && detach.body.get().contains("image-a"),
        "the reload sent {} instead of the image detach",
        detach.body.get()
    );
    sidecars.stop();
    service.join().unwrap();
}

/// The variable that runs `a_persistent_line_is_decoded_once_before_its_dispatch` in a child process: the count of the decodes belongs
/// to the process, and the other tests of this binary run in parallel threads of it.
const DECODES_CHILD: &str = "SOKSAK_DECODES_CHILD";

// The reader of a persistent connection decodes a line once, the body of a message once and the member image of the body once, and
// dispatches the message by what it found: a message without an image costs two decodes and a message with an image three. The
// service echoes each line that the host sends, so each body comes back as a message of the surface.
// contract: sidecars-transport.persistent.decodes-a-line-once
#[test]
fn a_persistent_line_is_decoded_once_before_its_dispatch() {
    if std::env::var_os(DECODES_CHILD).is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "a_persistent_line_is_decoded_once_before_its_dispatch",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(DECODES_CHILD, "1")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "the child ended with {:?}: {}{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service_directory = config_directory.path().join("services/echo");
    std::fs::create_dir_all(&service_directory).unwrap();
    let socket_path = service_directory.join("decodes.sock");
    let listener = test_system::bind_listener(&socket_path).unwrap();
    let endpoint = serde_json::json!({
        "protocol": 1,
        "pid": std::process::id(),
        "socket": test_system::endpoint_address(&socket_path),
        "token": "decodes-token"
    });
    std::fs::write(
        service_directory.join("endpoint.json"),
        serde_json::to_vec(&endpoint).unwrap(),
    )
    .unwrap();
    // The service answers hello and echoes each surface request.
    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            let request: serde_json::Value = serde_json::from_str(&line).unwrap();
            let reply = if request["operation"] == "hello" {
                serde_json::json!({"operation": "hello", "protocol": 1, "ok": true}).to_string()
            } else {
                line.trim_end().to_string()
            };
            if writeln!(stream, "{reply}").is_err() {
                return;
            }
            line.clear();
        }
    });
    let fixture = files(
        r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#,
    );
    let declarations = declare(&fixture, executable_directory.path());
    let sidecars = Sidecars::new(&declarations, config_directory.path().to_path_buf()).unwrap();
    let (owner, events) = owner("decodes", "/projects/decodes");
    // The first send connects; the decodes of its echo are not counted.
    sidecars
        .send_as(&owner, ECHO, "surface", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    let mut failures = Vec::new();
    for (body, decodes) in [
        (r#"{"operation":"output","data":"x"}"#, 2),
        (r#"{"error":"failed"}"#, 2),
        (
            r#"{"image":{"want":{"name":"terminal","generation":1}}}"#,
            3,
        ),
    ] {
        let before = soksak_host::message_body::message_decodes();
        sidecars
            .send_as(&owner, ECHO, "surface", &raw(body))
            .unwrap();
        events.recv().unwrap();
        let got = soksak_host::message_body::message_decodes() - before;
        if got != decodes {
            failures.push(format!(
                "the reader decoded the message of the body {body} {got} times, want {decodes}"
            ));
        }
    }
    sidecars.stop();
    assert!(
        failures.is_empty(),
        "the line, the body and the member image are decoded once each: {failures:?}"
    );
}

/// The update of plugin probe to 0.3.0 that the service of the replace fixture, which runs 0.0.6, holds.
fn held_by_fixture() -> soksak_sok::service_hold::Held {
    soksak_sok::service_hold::Held {
        plugin: "probe".to_string(),
        version: "0.3.0".to_string(),
        sidecars: vec![soksak_sok::service_hold::HeldSidecar {
            sidecar: ECHO.to_string(),
            planned: "0.0.8".to_string(),
            running: Some("0.0.6".to_string()),
        }],
        error: format!(
            "plugin probe 0.3.0: sidecar {ECHO} 0.0.8 waits for the end of its running service 0.0.6"
        ),
    }
}

// contract: sidecars-transport.plugin-operation.reads-the-running-version-without-a-start
#[test]
fn the_running_services_attach_to_a_live_service_and_start_none() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.7",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    assert_eq!(
        sidecars.running_services().unwrap(),
        soksak_sok::service_hold::Services::from([(ECHO.to_string(), Some("0.0.6".to_string()))])
    );
    assert_eq!(*service.operations.lock().unwrap(), ["hello"]);
    sidecars.stop();
    // A sidecar without a live service has none, and the attach starts no executable for it.
    let empty = folder::Folder::new();
    let unstarted = replace_sidecars(empty.path(), executable_directory.path());
    assert_eq!(
        unstarted.running_services().unwrap(),
        soksak_sok::service_hold::Services::new()
    );
    assert!(!empty.path().join("services/echo/endpoint.json").exists());
    unstarted.stop();
}

// contract: sidecars-transport.plugin-operation.ends-the-holding-service-and-holds-its-start
#[test]
fn a_plugin_operation_ends_the_holding_service_and_starts_the_next_after_it() {
    let executable_directory = folder::Folder::new();
    let config_directory = folder::Folder::new();
    let writer = records::start_writer(config_directory.path());
    let mut service = serve_replace_service(
        config_directory.path(),
        executable_directory.path(),
        "0.0.6",
        "0.0.8",
        Duration::ZERO,
        0,
    );
    let sidecars = replace_sidecars(config_directory.path(), executable_directory.path());
    let (owner, events) = owner("replace", "/projects/replace");
    sidecars
        .send_as(&owner, ECHO, "surface-1", &raw(r#"{"operation":"open"}"#))
        .unwrap();
    events.recv().unwrap();
    let held = held_by_fixture();
    // Before the first list of the layouts the sessions of the service are not known, so the operation ends nothing.
    let (services, holds) = sidecars.held_services(&held);
    assert!(holds && services[0].sessions.is_none(), "{services:?}");
    assert_eq!(
        sidecars.end_services(&held),
        Err(format!(
            "plugin probe: the sessions of sidecar {ECHO} are not known"
        ))
    );
    sidecars
        .retain_sessions(&[layout_surface("surface-1")])
        .unwrap();
    let (services, holds) = sidecars.held_services(&held);
    assert!(holds && services[0].sessions == Some(1), "{services:?}");
    sidecars.begin_plugin_operation();
    sidecars.end_services(&held).unwrap();
    assert_eq!(
        *service.operations.lock().unwrap(),
        ["hello", "", "retain", "close-owner", "shutdown"]
    );
    // The reconnection waits for the end of the operation, so the installed service starts after it: the first of the
    // waiting record and the start of the installed service decides the check.
    let (first, order) = channel();
    let waited = first.clone();
    let (writer_handle, config) = (Arc::clone(&writer), config_directory.path().to_path_buf());
    thread::spawn(move || {
        records::await_text(
            &writer_handle,
            &config,
            &format!("sidecar {ECHO}: the start waits for the end of the plugin operation"),
        );
        // The check stopped waiting after the first event, so no one receives a later one.
        let _ = waited.send("waits");
    });
    let second = std::mem::replace(&mut service.second, channel().1);
    let (started_sender, started) = channel();
    thread::spawn(move || {
        if let Ok(time) = second.recv() {
            let _ = started_sender.send(time);
            let _ = first.send("started");
        }
    });
    assert_eq!(
        order.recv().unwrap(),
        "waits",
        "a service started during the plugin operation"
    );
    sidecars.end_plugin_operation();
    started.recv().unwrap();
    let notice = events.recv().unwrap();
    let event: serde_json::Value = serde_json::from_str(notice.body.get()).unwrap();
    assert_eq!(
        (event["event"].as_str(), event["connected"].as_bool()),
        (Some("connection"), Some(true))
    );
    let log = records::records_text(config_directory.path(), &writer);
    let ended = format!("sidecar {ECHO}: service 0.0.6 ended for plugin probe 0.3.0");
    assert!(log.contains(&ended), "the log has no {ended:?}: {log}");
    let planned = soksak_sok::service_hold::Held {
        sidecars: vec![soksak_sok::service_hold::HeldSidecar {
            sidecar: ECHO.to_string(),
            planned: "0.0.8".to_string(),
            running: None,
        }],
        ..held
    };
    let (services, holds) = sidecars.held_services(&planned);
    assert!(
        !holds,
        "the service of the planned version still holds: {services:?}"
    );
    sidecars.stop();
}

/// The `host.sidecar.outdated` records of the event log of `config` after its writer flushed, as their fields.
fn outdated_fields(
    config: &Path,
    writer: &soksak_host::event_log::EventLog,
) -> Vec<serde_json::Value> {
    writer.flush().unwrap();
    records::read_events(&records::event_log_path(config))
        .into_iter()
        .filter(|event| {
            event["event"] == "host.sidecar.outdated" && event["fields"]["name"] == OUTDATED
        })
        .map(|event| event["fields"].clone())
        .collect()
}

// contract: sidecars-transport.hello.records-an-outdated-connection
#[test]
fn an_outdated_service_connection_records_its_event() {
    use soksak_host::event_record::use_host_event_log;
    let cases: [(Option<&str>, Vec<serde_json::Value>); 3] = [
        (
            Some("0.0.6"),
            vec![serde_json::json!({"name": OUTDATED, "running": "0.0.6", "installed": "0.0.7"})],
        ),
        (
            None,
            vec![serde_json::json!({"name": OUTDATED, "running": null, "installed": "0.0.7"})],
        ),
        (Some("0.0.7"), vec![]),
    ];
    for (version, want) in cases {
        let executable_directory = folder::Folder::new();
        let config_directory = folder::Folder::new();
        let service_directory = config_directory.path().join("services/echo");
        std::fs::create_dir_all(&service_directory).unwrap();
        let socket_path = service_directory.join("version.sock");
        let listener = test_system::bind_listener(&socket_path).unwrap();
        let endpoint = serde_json::json!({
            "protocol": 1,
            "pid": std::process::id(),
            "socket": test_system::endpoint_address(&socket_path),
            "token": "version-token"
        });
        std::fs::write(
            service_directory.join("endpoint.json"),
            serde_json::to_vec(&endpoint).unwrap(),
        )
        .unwrap();
        // The service answers hello with the version of the case and echoes each surface request.
        let reply_version = version.map(str::to_string);
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                let request: serde_json::Value = serde_json::from_str(&line).unwrap();
                let reply = if request["operation"] == "hello" {
                    let mut answer =
                        serde_json::json!({"operation": "hello", "protocol": 1, "ok": true});
                    if let Some(version) = &reply_version {
                        answer["version"] = serde_json::json!(version);
                    }
                    answer.to_string()
                } else {
                    line.trim_end().to_string()
                };
                if writeln!(stream, "{reply}").is_err() {
                    return;
                }
                line.clear();
            }
        });
        let writer = records::start_writer(config_directory.path());
        // The sidecar has its own name, because the writer is process-wide and the records of the other tests of this file reach it.
        let fixture: Files = vec![(
            OUTDATED,
            r#"{"executable":"echo","displayName":"soksak://sidecar/probe","protocol":1,"transport":"persistent"}"#.to_string(),
        )];
        let mut declarations = declare(&fixture, executable_directory.path());
        declarations[0].version = "0.0.7".to_string();
        let sidecars = Sidecars::new(&declarations, config_directory.path().to_path_buf()).unwrap();
        let (owner, events) = owner("version-event", "/projects/version-event");
        sidecars
            .send_as(&owner, OUTDATED, "surface", &raw(r#"{"operation":"open"}"#))
            .unwrap();
        events.recv().unwrap();
        assert_eq!(
            outdated_fields(config_directory.path(), &writer),
            want,
            "hello version {version:?}"
        );
        sidecars.stop();
        use_host_event_log(None);
    }
}
