use super::*;

fn write_endpoint_file(dir: &Path, text: &str) {
    std::fs::write(dir.join("endpoint.json"), text).expect("endpoint.json");
}

// endpoint.json names the socket and the process of a running application; a missing file names no running application, and
// a file without an address, with another transport or that is not JSON is refused with its path.
// contract: cli.endpoint.file-names-a-running-application
#[test]
fn the_endpoint_file_names_a_running_application_or_is_refused() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let dir = folder.path();
    let file = dir.join("endpoint.json").display().to_string();
    match read_running_endpoint(dir) {
        Ok(Err(not_running)) => assert_eq!(
            not_running,
            format!("{file} does not exist; the application is not running")
        ),
        _ => panic!("a missing endpoint.json does not name an application that is not running"),
    }
    let pid = std::process::id();
    // The transport of this system: unix on Unix, pipe on Windows.
    let transport = crate::test_system::ENDPOINT_TRANSPORT;
    let (_, connections) = platform::current()
        .expect("the platform")
        .endpoint_transport();
    write_endpoint_file(
        dir,
        &format!(r#"{{"transport":"{transport}","address":"/tmp/app.sock","pid":{pid}}}"#),
    );
    let endpoint = read_endpoint(dir).expect("the endpoint of a running process");
    assert_eq!(endpoint.address, "/tmp/app.sock");
    assert_eq!(endpoint.pid as u32, pid);
    let cases = [
        (
            format!(r#"{{"transport":"{transport}","pid":12}}"#),
            format!("{file} has no address or pid"),
        ),
        (
            format!(r#"{{"transport":"{transport}","address":"/tmp/app.sock","pid":0}}"#),
            format!("{file} has no address or pid"),
        ),
        (
            r#"{"transport":"tcp","address":"127.0.0.1:1","pid":12}"#.to_string(),
            format!("{file} has transport tcp; this command line connects to {connections}"),
        ),
    ];
    for (text, want) in cases {
        write_endpoint_file(dir, &text);
        match read_running_endpoint(dir) {
            Err(error) => assert_eq!(error, want, "{text}"),
            Ok(_) => panic!("{text} is not refused"),
        }
    }
    write_endpoint_file(dir, r#"{"transport":"#);
    match read_running_endpoint(dir) {
        Err(error) => assert!(
            error.starts_with(&format!("{file} is not valid JSON: ")),
            "{error}"
        ),
        Ok(_) => panic!("a file that is not JSON is not refused"),
    }
}

/// Accepts one connection and answers its frames with `answer`, and closes it after the answer that returns true.
fn frame_server(
    dir: &Path,
    answer: impl Fn(&Value, &mut dyn FnMut(&str)) -> bool + Send + 'static,
) -> (String, std::thread::JoinHandle<Result<(), String>>) {
    let address = dir.join("e.sock");
    let listener = crate::test_system::LocalListener::bind(&address).expect("socket");
    let server = std::thread::spawn(move || -> Result<(), String> {
        let (mut conn, _) = listener.accept().map_err(|error| error.to_string())?;
        drop(listener);
        let mut failure = None;
        loop {
            let mut header = [0u8; 4];
            if conn.read_exact(&mut header).is_err() {
                break;
            }
            let mut body = vec![0u8; u32::from_be_bytes(header) as usize];
            conn.read_exact(&mut body)
                .map_err(|error| error.to_string())?;
            let request: Value =
                serde_json::from_slice(&body).map_err(|error| error.to_string())?;
            let mut write = |frame: &str| {
                let mut bytes = (frame.len() as u32).to_be_bytes().to_vec();
                bytes.extend_from_slice(frame.as_bytes());
                if let Err(error) = conn.write_all(&bytes) {
                    failure = Some(error.to_string());
                }
            };
            if answer(&request, &mut write) {
                break;
            }
        }
        failure.map_or(Ok(()), Err)
    });
    (crate::test_system::endpoint_address(&address), server)
}

// A request is written as one frame; the notifications before its answer go to notify, the answer gives the result as the
// original JSON, and an error answer is returned with its code. listen ends with the close of the connection.
// contract: cli.endpoint.request-receives-its-answer-after-the-notifications
#[test]
fn a_request_receives_its_answer_and_the_notifications_before_it() {
    let folder = tempfile::tempdir().expect("temporary folder");
    let (address, server) = frame_server(folder.path(), |request, write| {
        match request["method"].as_str() {
            Some("probe.echo") => {
                if request["params"] != serde_json::json!({"a": 1})
                    || request["jsonrpc"] != "2.0"
                    || request["id"] != 1
                {
                    write(
                        r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32602,"message":"unexpected request"}}"#,
                    );
                    return false;
                }
                write(r#"{"jsonrpc":"2.0","method":"probe.note","params":{"n":1}}"#);
                write(r#"{"jsonrpc":"2.0","id":1,"result":{"ok": true}}"#);
                false
            }
            Some("probe.missing") => {
                write(
                    r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32601,"message":"no such method"}}"#,
                );
                false
            }
            Some("probe.end") => {
                write(r#"{"jsonrpc":"2.0","id":3}"#);
                write(r#"{"jsonrpc":"2.0","method":"probe.note","params":{"n":2}}"#);
                true
            }
            _ => false,
        }
    });
    let mut client = Client::dial(&Endpoint {
        address,
        pid: std::process::id() as i32,
    })
    .expect("connection");
    let mut notes = Vec::new();
    let mut notify = |method: &str, params: &RawValue| -> Result<(), String> {
        notes.push(format!("{method} {}", params.get()));
        Ok(())
    };
    let result = client
        .request("probe.echo", Some(serde_json::json!({"a": 1})), &mut notify)
        .expect("probe.echo");
    assert_eq!(result, r#"{"ok": true}"#);
    match client.request("probe.missing", None, &mut notify) {
        Err(failure @ Failure::Endpoint { code: -32601, .. }) => {
            assert_eq!(failure.to_string(), "no such method (-32601)")
        }
        other => panic!(
            "probe.missing answered {:?}",
            other.map_err(|f| f.to_string())
        ),
    }
    assert_eq!(
        client
            .request("probe.end", None, &mut notify)
            .expect("probe.end"),
        "null"
    );
    assert_eq!(client.listen(&mut notify), "endpoint connection closed");
    assert_eq!(notes, [r#"probe.note {"n":1}"#, r#"probe.note {"n":2}"#]);
    client.close().expect("close");
    server.join().expect("server thread").expect("server");
}

// A frame whose length is over the limit is refused before its body is read.
// contract: cli.endpoint.frame-over-the-limit-is-refused
#[test]
fn a_frame_over_the_length_limit_is_refused() {
    let header = ((MAX_FRAME_LENGTH + 1) as u32).to_be_bytes();
    match read_message(&mut &header[..]) {
        Err(error) => assert_eq!(
            error,
            format!(
                "invalid frame from endpoint: frame length {} exceeds limit {MAX_FRAME_LENGTH}",
                MAX_FRAME_LENGTH + 1
            )
        ),
        Ok(_) => panic!("a frame over the limit is read"),
    }
    match read_message(&mut &[0u8, 0][..]) {
        Err(error) => assert_eq!(error, "endpoint connection closed"),
        Ok(_) => panic!("a cut header is read"),
    }
}
