//! The record of the endpoint methods (docs/spec/logging.md#entrances): every request of a client is the event
//! `host.endpoint.call` with the performance trace off. The same cases run in the Go host. The page of the window is the page of
//! an endpoint case (tests/support/endpoint_case.rs).

use soksak_host_test_support::platform as endpoint_client;

use endpoint_client::Connection;

use soksak_host_test_support::endpoint_case;

use endpoint_case::{
    CaseProcessSurface, Exchange, exchange, refused_exchange, serve_page, serve_page_answering,
};

use soksak_host_test_support::records;

use std::path::Path;
use std::sync::Mutex;

use serde_json::{Value, json};
use soksak_host::endpoint;
use soksak_host::event_record::use_host_event_log;

/// The records of the host are process-wide, so the tests of this file run one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// Runs `body` with a writer attached, an endpoint with a connection whose page follows `exchanges`, and the performance trace
/// off; it returns the events `host.endpoint.call` that the writer stored. The test fails when the endpoint deviates from the
/// exchanges.
fn calls_of(exchanges: Vec<Exchange>, body: impl FnOnce(&mut Connection)) -> Vec<Value> {
    calls_answering(exchanges, None, body)
}

/// calls_of whose window owner answers process_surface for the process of the connection.
fn calls_answering(
    exchanges: Vec<Exchange>,
    process_surface: Option<CaseProcessSurface>,
    body: impl FnOnce(&mut Connection),
) -> Vec<Value> {
    let _serial = SERIAL.lock().unwrap_or_else(|poison| poison.into_inner());
    assert!(
        !soksak_host::performance::enabled(),
        "the performance trace is on"
    );
    let served = serve_page_answering("test-record", exchanges, process_surface);
    let mut connection = served.open();
    body(&mut connection);
    served.finish();
    served.log.flush().unwrap();
    let calls = events_of(served.config.path());
    use_host_event_log(None);
    calls
}

fn events_of(config: &Path) -> Vec<Value> {
    records::read_events(&records::event_log_path(config))
        .into_iter()
        .filter(|event| event["event"] == "host.endpoint.call")
        .collect()
}

fn request(connection: &mut Connection, id: u64, method: &str, params: Value) -> Value {
    endpoint::write_frame(
        connection,
        &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}),
    )
    .unwrap();
    endpoint::read_frame(connection)
        .unwrap()
        .expect("the endpoint closed the connection")
}

// contract: endpoint.record.call-is-an-event
#[test]
fn an_endpoint_request_is_an_event_while_the_trace_is_off() {
    let calls = calls_of(
        vec![
            exchange("status.get", json!({"name": "core.layout"}), Value::Null),
            exchange("status.watch", json!({"name": "core.layout"}), Value::Null),
            // The close of the connection ends its watch, so the endpoint sends this unwatch to the page.
            exchange(
                "status.unwatch",
                json!({"name": "core.layout"}),
                Value::Null,
            ),
        ],
        |connection| {
            request(connection, 1, "windows.list", Value::Null);
            request(
                connection,
                2,
                "status.get",
                json!({"window": "main", "name": "core.layout"}),
            );
            request(
                connection,
                3,
                "status.watch",
                json!({"window": "main", "name": "core.layout"}),
            );
        },
    );
    assert_eq!(calls.len(), 3, "{calls:?}");
    let want = [
        ("windows.list", "null"),
        ("status.get", r#"{"name":"core.layout","window":"main"}"#),
        ("status.watch", r#"{"name":"core.layout","window":"main"}"#),
    ];
    for (call, (name, args)) in calls.iter().zip(want) {
        let fields = &call["fields"];
        assert_eq!(call["layer"], "host", "{call}");
        assert_eq!(call["level"], "debug", "{call}");
        assert_eq!(fields["name"], name, "{call}");
        // The arguments are compared as JSON: the order of their members is not part of the record.
        let recorded: Value =
            serde_json::from_str(fields["args"].as_str().unwrap_or("")).unwrap_or(Value::Null);
        assert_eq!(
            recorded,
            serde_json::from_str::<Value>(args).unwrap(),
            "{call}"
        );
        assert_eq!(fields["ok"], true, "{call}");
        assert_eq!(fields["truncated"], false, "{call}");
        assert!(fields["micros"].as_u64().is_some(), "{call}");
        assert!(fields.get("error").is_none(), "{call}");
    }
}

// contract: endpoint.record.failure-names-the-error
#[test]
fn a_failed_endpoint_request_is_a_warning_with_its_error_text() {
    let mut reply = Value::Null;
    let calls = calls_of(Vec::new(), |connection| {
        reply = request(
            connection,
            1,
            "status.get",
            json!({"window": "absent", "name": "core.layout"}),
        );
    });
    let error = &reply["error"];
    assert!(error.is_object(), "{reply}");
    assert_eq!(calls.len(), 1, "{calls:?}");
    let text = format!(
        "{}: {}",
        error["code"].as_i64().unwrap(),
        error["message"].as_str().unwrap()
    );
    assert_eq!(calls[0]["level"], "warn", "{}", calls[0]);
    assert_eq!(calls[0]["fields"]["name"], "status.get");
    assert_eq!(calls[0]["fields"]["ok"], false);
    assert_eq!(calls[0]["fields"]["error"], text);
}

// contract: endpoint.record.designed-refusal-is-info
#[test]
fn the_refusal_of_a_process_of_no_surface_is_info_with_its_reason() {
    let refused = "process 1 is not a process of a surface: no parent process of it is a running sidecar of the application that started it for a surface";
    let (mut refusal, mut failure) = (Value::Null, Value::Null);
    let calls = calls_answering(
        Vec::new(),
        Some(CaseProcessSurface::Refused(refused.to_string())),
        |connection| {
            refusal = request(connection, 1, "agent.surface", Value::Null);
            failure = request(
                connection,
                2,
                "status.get",
                json!({"window": "absent", "name": "core.layout"}),
            );
        },
    );
    assert_eq!(refusal["error"]["code"], 1014, "{refusal}");
    assert!(failure["error"].is_object(), "{failure}");
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0]["level"], "info", "{}", calls[0]);
    assert_eq!(calls[0]["fields"]["name"], "agent.surface");
    assert_eq!(calls[0]["fields"]["ok"], false);
    assert_eq!(calls[0]["fields"]["reason"], "process-of-no-surface");
    assert_eq!(calls[0]["fields"]["error"], format!("1014: {refused}"));
    // Another failure keeps the level warn and has no reason.
    assert_eq!(calls[1]["level"], "warn", "{}", calls[1]);
    assert!(calls[1]["fields"].get("reason").is_none(), "{}", calls[1]);
}

// contract: endpoint.record.refusal-of-the-request-is-info
#[test]
fn a_refusal_of_the_request_itself_is_info_with_its_reason() {
    let requests = [
        (
            json!({"window": "main", "name": "probe.state"}),
            1002,
            Some("not-registered"),
        ),
        (
            json!({"window": "main", "name": "host.nosuch"}),
            1001,
            Some("unknown-name"),
        ),
        (json!({"window": "main"}), -32602, Some("invalid-params")),
        // A window that does not exist, or the end of the document that owns a name, can be a failure of the application.
        (
            json!({"window": "absent", "name": "core.layout"}),
            1003,
            None,
        ),
    ];
    let mut replies = Vec::new();
    let calls = calls_of(
        vec![refused_exchange(
            "status.get",
            json!({"name": "probe.state"}),
            1002,
            "status probe.state is not registered",
        )],
        |connection| {
            for (id, (params, _, _)) in requests.iter().enumerate() {
                replies.push(request(
                    connection,
                    id as u64 + 1,
                    "status.get",
                    params.clone(),
                ));
            }
        },
    );
    assert_eq!(calls.len(), requests.len(), "{calls:?}");
    for (i, (params, code, reason)) in requests.iter().enumerate() {
        assert_eq!(
            replies[i]["error"]["code"], *code,
            "status.get {params}: {}",
            replies[i]
        );
        let level = if reason.is_some() { "info" } else { "warn" };
        assert_eq!(
            calls[i]["level"], level,
            "status.get {params}: {}",
            calls[i]
        );
        assert_eq!(calls[i]["fields"]["ok"], false, "{}", calls[i]);
        assert_eq!(
            calls[i]["fields"].get("reason").and_then(Value::as_str),
            *reason,
            "status.get {params}: {}",
            calls[i]
        );
    }
}

// contract: endpoint.record.arguments-are-cut-before-copying
#[test]
fn the_arguments_of_an_endpoint_event_are_cut_at_the_bound() {
    let calls = calls_of(Vec::new(), |connection| {
        // Multi-byte characters put the bound inside a character.
        let name = format!("core.{}", "é".repeat(3000));
        request(
            connection,
            1,
            "status.get",
            json!({"window": "main", "name": name}),
        );
    });
    assert_eq!(calls.len(), 1, "{calls:?}");
    let args = calls[0]["fields"]["args"].as_str().unwrap();
    assert!(
        args.len() <= 1024 && args.len() >= 1021,
        "args of {} bytes",
        args.len()
    );
    assert_eq!(calls[0]["fields"]["truncated"], true);
}

// contract: endpoint.record.end-is-an-event
#[test]
fn the_end_of_a_connection_is_an_event_after_the_unwatch_of_its_watch() {
    let _serial = SERIAL.lock().unwrap_or_else(|poison| poison.into_inner());
    let served = serve_page(
        "test-record",
        vec![
            exchange("status.watch", json!({"name": "core.layout"}), Value::Null),
            exchange(
                "status.unwatch",
                json!({"name": "core.layout"}),
                Value::Null,
            ),
        ],
    );
    let mut connection = served.open();
    request(
        &mut connection,
        1,
        "status.watch",
        json!({"window": "main", "name": "core.layout"}),
    );
    drop(connection);
    // The release of the watch is answered at once by the case page, so the end is stored well within the bound.
    let ends = records::await_events(
        &served.log,
        served.config.path(),
        "host.endpoint.end",
        1,
        std::time::Duration::from_secs(10),
    );
    assert!(
        served.page.exhausted(),
        "the end was stored before the unwatch of the page"
    );
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!(ends[0]["layer"], "host", "{ends:?}");
    assert_eq!(ends[0]["level"], "debug", "{ends:?}");
    assert_eq!(
        ends[0]["fields"],
        json!({"subscriptions": 1, "failed": 0}),
        "{ends:?}"
    );
    served.finish();
    use_host_event_log(None);
}

// contract: endpoint.record.failed-release-is-counted
#[test]
fn a_failed_release_of_a_closed_connection_is_counted_and_an_error_record() {
    let _serial = SERIAL.lock().unwrap_or_else(|poison| poison.into_inner());
    let served = serve_page(
        "test-record",
        vec![
            exchange("status.watch", json!({"name": "core.layout"}), Value::Null),
            refused_exchange(
                "status.unwatch",
                json!({"name": "core.layout"}),
                1002,
                "the page refused the release",
            ),
        ],
    );
    let mut connection = served.open();
    request(
        &mut connection,
        1,
        "status.watch",
        json!({"window": "main", "name": "core.layout"}),
    );
    drop(connection);
    let ends = records::await_events(
        &served.log,
        served.config.path(),
        "host.endpoint.end",
        1,
        std::time::Duration::from_secs(10),
    );
    assert_eq!(ends.len(), 1, "{ends:?}");
    assert_eq!(
        ends[0]["fields"],
        json!({"subscriptions": 0, "failed": 1}),
        "{ends:?}"
    );
    let releases: Vec<Value> = records::read_events(&records::event_log_path(served.config.path()))
        .into_iter()
        .filter(|event| {
            event["event"] == "host.record.error" && event["fields"]["where"] == "endpoint release"
        })
        .collect();
    assert_eq!(releases.len(), 1, "{releases:?}");
    assert_eq!(
        releases[0]["fields"]["text"], "core.layout on main: the page refused the release",
        "{releases:?}"
    );
    served.finish();
    use_host_event_log(None);
}

// contract: endpoint.record.unanswered-request-is-an-error
#[test]
fn a_window_request_without_a_result_after_the_bound_is_an_error_record() {
    let _serial = SERIAL.lock().unwrap_or_else(|poison| poison.into_inner());
    let served = serve_page(
        "test-record",
        vec![
            exchange("status.watch", json!({"name": "core.layout"}), Value::Null).held(),
            exchange(
                "status.unwatch",
                json!({"name": "core.layout"}),
                Value::Null,
            ),
        ],
    );
    let mut connection = served.open();
    endpoint::write_frame(
        &mut connection,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "status.watch", "params": {"window": "main", "name": "core.layout"}}),
    )
    .unwrap();
    assert!(
        served.page.await_call(),
        "the page received no status.watch"
    );
    // The record comes at the bound of 10 seconds after the request; the wait ends a case whose record does not come.
    let records = records::await_events(
        &served.log,
        served.config.path(),
        "host.record.error",
        1,
        std::time::Duration::from_secs(20),
    );
    assert_eq!(
        records[0]["fields"]["where"], "endpoint window request",
        "{records:?}"
    );
    assert_eq!(
        records[0]["fields"]["text"], "status.watch on main is in progress after 10s",
        "{records:?}"
    );
    served.page.release().unwrap();
    let reply = endpoint::read_frame(&mut connection)
        .unwrap()
        .expect("the endpoint closed the connection");
    assert_eq!(reply["result"], Value::Null, "{reply}");
    drop(connection);
    served.finish();
    use_host_event_log(None);
}
