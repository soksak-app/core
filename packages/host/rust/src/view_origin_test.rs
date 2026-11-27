use super::{
    ViewChannels, ViewIngress, accept_view_message, register_view_source,
    retire_view_before_replacement,
};
use crate::event_record::{buffered_fields, buffered_fields_of};
use crate::framework::{Channel, InvokeResponseBody};
use crate::windows::{ViewSourceEvent, WindowData};
use std::sync::{Arc, Mutex, PoisonError};

// contract: view.origin.retired-callback-is-cancelled
#[test]
fn a_retired_view_callback_is_cancelled_before_dispatch() {
    let _trace = crate::performance::test_trace();
    let channels = ViewChannels::default();
    let retired = channels.register_origin("surface", "probe", 1);
    let _current = channels.register_origin("surface", "probe", 2);

    let mut dispatches = 0;
    if accept_view_message(
        &channels,
        "probe",
        "surface",
        &retired,
        r#"{"message":{"sok":1,"id":7,"command":"probe.run","params":{}}}"#,
    ) {
        dispatches += 1;
    }
    assert_eq!(dispatches, 0, "the retired call does not reach dispatch");
    assert_eq!(
        channels.ingress(
            "surface",
            &retired,
            r#"{"message":{"sok":1,"id":7,"command":"probe.run","params":{}}}"#
        ),
        ViewIngress::Cancelled
    );
    assert!(
        buffered_fields("host.trace.view.callback-cancelled")
            .iter()
            .any(|fields| fields["surface"] == "surface" && fields["reason"] == "retired-origin"),
        "the canceled callback has a trace record"
    );
}

mod view_decode {
    use super::super::{ViewChannels, ViewDispatch};
    use serde_json::json;

    // contract: view.dispatch.decodes-envelope-once
    #[test]
    fn a_current_view_envelope_is_decoded_once_for_every_dispatch_kind() {
        for message in [
            json!({"reply": 1, "result": {"items": [1, 2, 3]}}),
            json!({"id": 2, "command": "probe.run", "params": {"items": [1, 2, 3]}}),
            json!({"event": "view.ready", "plugin": "probe", "document": "doc-1", "time_origin": 1791948729050.0}),
        ] {
            let channels = ViewChannels::default();
            channels.register("surface", "probe", 1);
            let value = json!({"message": message}).to_string();
            let mut decodes = 0;
            let result = channels.dispatch_with_decoder("surface", &value, |text| {
                decodes += 1;
                if decodes > 1 {
                    return Err("a second envelope decode is forbidden".to_string());
                }
                serde_json::from_str(text).map_err(|error| error.to_string())
            });
            assert!(result.is_ok(), "{message}: {result:?}");
            assert_eq!(decodes, 1, "{message}");
            match result.unwrap() {
                ViewDispatch::Reply(payload) => assert_eq!(payload["result"], message["result"]),
                ViewDispatch::Call(payload) => assert_eq!(payload["params"], message["params"]),
                ViewDispatch::Log(_) => panic!("the probe command is not a log request"),
                ViewDispatch::Ready(ready) => assert_eq!(ready, Ok(true)),
            }
        }
    }

    // contract: view.message.unknown-event
    #[test]
    fn view_dispatch_refuses_an_unknown_event_and_forwards_nothing() {
        let channels = ViewChannels::default();
        channels.register("surface", "probe", 1);
        let dispatched = channels.dispatch(
            "surface",
            r#"{"message":{"event":"declared-ui.snapshot","plugin":"probe","status":"probe.lines","seq":1,"value":null,"skipped":0}}"#,
        );
        assert_eq!(
            dispatched,
            Ok(ViewDispatch::Ready(Err(
                "surface: view event \"declared-ui.snapshot\" is unknown".to_string()
            ))),
        );
    }

    // contract: view.dispatch.preserves-precedence-and-errors
    #[test]
    fn view_dispatch_preserves_precedence_and_invalid_field_errors() {
        let channels = ViewChannels::default();
        channels.register("surface", "probe", 1);
        let forwarded = channels
            .dispatch(
                "surface",
                r#"{"message":{"reply":1,"result":{"kept":true},"command":"probe.run","id":2}}"#,
            )
            .unwrap();
        assert!(matches!(forwarded, ViewDispatch::Reply(_)));
        let canceled = channels
            .dispatch(
                "surface",
                r#"{"message":{"id":2,"command":null,"cancel":true}}"#,
            )
            .unwrap();
        assert!(matches!(canceled, ViewDispatch::Call(value) if value["cancel"] == true));
        let ready = channels.dispatch("surface", r#"{"message":{"command":null,"cancel":null,"event":"view.ready","plugin":"probe","document":"doc-1","time_origin":1791948729050}}"#);
        assert_eq!(ready, Ok(ViewDispatch::Ready(Ok(true))));
        let invalid = channels
            .dispatch(
                "surface",
                r#"{"message":{"reply":null,"command":"probe.run","id":2}}"#,
            )
            .unwrap_err();
        assert!(
            invalid.contains("view reply has no integer id"),
            "{invalid}"
        );
        let invalid = channels.dispatch("surface", "not JSON").unwrap_err();
        assert!(invalid.contains("view message is not JSON"), "{invalid}");
        let overflow = channels.dispatch(
            "surface",
            r#"{"message":{"event":"view.error","plugin":"probe","reason":"queue full for probe"}}"#,
        );
        assert_eq!(
            overflow,
            Ok(ViewDispatch::Ready(Err("queue full for probe".to_string())))
        );
    }

    // contract: view.call.forward
    #[test]
    fn a_view_call_transfers_the_owned_params_tree_without_copying_it() {
        let channels = ViewChannels::default();
        channels.register("surface", "probe", 1);
        let params = json!({"items": [{"text": "kept parameter allocation"}]});
        let pointer = params["items"][0]["text"].as_str().unwrap().as_ptr() as usize;
        let mut message = json!({"id": 7, "command": "probe.run", "cids": ["cause-1"]});
        message["params"] = params;
        let payload = channels
            .call_received(
                "surface",
                super::super::ViewReceived {
                    message: Some(message),
                    error: None,
                },
            )
            .expect("valid call")
            .expect("forwarded call");
        assert_eq!(
            payload["params"]["items"][0]["text"],
            "kept parameter allocation"
        );
        assert_eq!(
            payload["params"]["items"][0]["text"]
                .as_str()
                .unwrap()
                .as_ptr() as usize,
            pointer,
            "forwarding must transfer the decoded params tree without copying it"
        );
        assert_eq!(payload["cids"], json!(["cause-1"]));
        assert_eq!(
            channels.end_calls("surface"),
            vec![("probe".to_string(), "probe.run".to_string())]
        );
        for message in [
            json!({"id": 8, "command": "probe.run"}),
            json!({"id": 9, "command": "probe.run", "params": null}),
        ] {
            let payload = channels
                .call_received(
                    "surface",
                    super::super::ViewReceived {
                        message: Some(message),
                        error: None,
                    },
                )
                .expect("valid default params")
                .expect("forwarded default params");
            assert_eq!(payload["params"], serde_json::Value::Null);
            assert!(payload.get("cids").is_none());
        }
    }
}

// contract: view.origin.current-callback-is-dispatched
#[test]
fn a_current_view_callback_enters_dispatch() {
    let channels = ViewChannels::default();
    let current = channels.register_origin("surface", "probe", 1);

    assert!(accept_view_message(
        &channels,
        "probe",
        "surface",
        &current,
        r#"{"message":{"sok":1,"id":7,"command":"probe.run","params":{}}}"#,
    ));
}

// contract: view.log.uses-direct-writer
#[test]
fn a_runtime_log_call_is_not_forwarded_to_the_workbench() {
    let channels = ViewChannels::default();
    channels.register_origin("runtime-log-surface", "probe", 1);
    channels.dispatch(
        "runtime-log-surface",
        r#"{"message":{"event":"view.ready","plugin":"probe","document":"doc-1","time_origin":1791948729050}}"#,
    ).expect("the view page is ready");
    let before = buffered_fields_of("host.view.call", "runtime-log-surface").len();
    // A call record of another surface between the two reads stands for a test that runs in parallel.
    crate::event_record::emit_host(
        crate::event_log::Level::Debug,
        "host.view.call",
        serde_json::json!({"plugin": "probe", "surface": "other-surface", "id": 1, "command": "probe.read"}),
    );

    let result = channels.dispatch(
        "runtime-log-surface",
        r#"{"message":{"sok":1,"id":17,"command":"runtime.log","params":{"action":"clock"}}}"#,
    );

    assert!(
        matches!(result, Ok(super::ViewDispatch::Log(_))),
        "runtime.log must use the direct writer path, not the workbench relay: {result:?}"
    );
    assert_eq!(
        buffered_fields_of("host.view.call", "runtime-log-surface").len(),
        before,
        "runtime.log must not emit a synthetic host.view.call"
    );
    for (message, expected) in [
        (
            r#"{"message":{"sok":1,"id":18,"command":"runtime.log","cancel":true,"params":{"action":"clock"}}}"#,
            "cancel must be true and name no command",
        ),
        (
            r#"{"message":{"sok":1,"id":19,"command":"runtime.log","cids":["cause-1"],"params":{"action":"clock"}}}"#,
            "log events carry their own cids",
        ),
    ] {
        let call = match channels.dispatch("runtime-log-surface", message) {
            Ok(super::ViewDispatch::Log(call)) => call,
            other => panic!("invalid runtime.log envelope lost its reply identity: {other:?}"),
        };
        assert!(
            call.request_error
                .as_deref()
                .is_some_and(|error| error.contains(expected)),
            "{call:?}"
        );
    }
}

// contract: view.log.retired-generation-cannot-write-as-replacement
#[test]
fn a_retired_log_request_does_not_match_the_replacement_page() {
    let channels = ViewChannels::default();
    let old_origin = channels.register_origin("surface", "probe", 1);
    channels
        .dispatch(
            "surface",
            r#"{"message":{"event":"view.ready","plugin":"probe","document":"doc-old","time_origin":1791948729050}}"#,
        )
        .expect("the old page is ready");
    let result = channels.dispatch(
        "surface",
        r#"{"message":{"sok":1,"id":17,"command":"runtime.log","params":{"action":"clock"}}}"#,
    );
    let call = match result {
        Ok(super::ViewDispatch::Log(call)) => call,
        other => panic!("runtime.log did not select the direct writer: {other:?}"),
    };
    assert!(channels.is_current_log_source(&call, &old_origin));

    let replacement = channels.register_origin("surface", "probe", 2);
    channels
        .dispatch(
            "surface",
            r#"{"message":{"event":"view.ready","plugin":"probe","document":"doc-new","time_origin":1791948729051}}"#,
        )
        .expect("the replacement page is ready");
    assert!(
        !channels.is_current_log_source(&call, &replacement),
        "the old call must not use the replacement generation or page"
    );
}

// contract: view.log-navigation-clears-ready-page
#[test]
fn a_view_log_request_is_refused_after_a_new_navigation_starts() {
    let channels = ViewChannels::default();
    channels.register("surface", "probe", 1);
    channels
        .dispatch(
            "surface",
            r#"{"message":{"event":"view.ready","plugin":"probe","document":"doc-1","time_origin":1791948729050}}"#,
        )
        .expect("the view page is ready");
    channels
        .state("surface", r#"{"loading":true,"navigations":1}"#)
        .expect("the new navigation is recorded");
    let result = channels.dispatch(
        "surface",
        r#"{"message":{"sok":1,"id":18,"command":"runtime.log","params":{"action":"clock"}}}"#,
    );
    let call = match result {
        Ok(super::ViewDispatch::Log(call)) => call,
        other => panic!("the not-ready page call lost its same-id reply: {other:?}"),
    };
    assert_eq!(call.id, 18);
    assert_eq!(
        call.request_error.as_deref(),
        Some("surface: runtime.log call has no ready page")
    );
}

// contract: view.log.same-id-replies
#[test]
fn a_view_writer_reply_keeps_the_call_id_for_results_and_errors() {
    let success =
        super::view_log_reply_message(17, &Ok(serde_json::json!({"ts_us": 1, "mono_ns": 2})));
    assert_eq!(
        success,
        serde_json::json!({"sok": 1, "id": 17, "result": {"ts_us": 1, "mono_ns": 2}})
    );
    let failure = super::view_log_reply_message(18, &Err("bad action".into()));
    assert_eq!(
        failure,
        serde_json::json!({"sok": 1, "id": 18, "error": {"code": -32000, "message": "bad action"}})
    );
}

// contract: view.ready.requires-document-and-positive-time-origin
#[test]
fn view_ready_requires_a_document_and_a_positive_time_origin() {
    let channels = ViewChannels::default();
    channels.register("surface", "probe", 1);
    for fields in [
        serde_json::json!({"time_origin": 1234.5}),
        serde_json::json!({"document": "", "time_origin": 1234.5}),
        serde_json::json!({"document": "doc-1"}),
        serde_json::json!({"document": "doc-1", "time_origin": 0}),
        serde_json::json!({"document": "doc-1", "time_origin": -1}),
        serde_json::json!({"document": "doc-1", "time_origin": "1234.5"}),
    ] {
        let mut ready = serde_json::json!({"event": "view.ready", "plugin": "probe"});
        for (key, value) in fields.as_object().unwrap() {
            ready[key] = value.clone();
        }
        let message = serde_json::json!({"message": ready}).to_string();
        let result = channels.dispatch("surface", &message).unwrap();
        assert!(
            matches!(result, super::ViewDispatch::Ready(Err(_))),
            "view.ready {fields} was accepted: {result:?}"
        );
        assert_eq!(
            channels.check_post("surface"),
            Err("surface has no ready document".into())
        );
    }
}

// contract: view.origin.retired-producer-error-is-preserved
#[test]
fn a_retired_view_error_keeps_its_producer_reason() {
    let channels = ViewChannels::default();
    let retired = channels.register_origin("surface", "probe", 1);
    let _current = channels.register_origin("surface", "probe", 2);

    let before = buffered_fields("host.record.error").len();
    assert!(
        !accept_view_message(
            &channels,
            "probe",
            "surface",
            &retired,
            r#"{"message":{"event":"view.error","plugin":"probe","reason":"uncaught error: origin-test"}}"#,
        ),
        "a retired error does not enter the current channel"
    );
    assert!(
        buffered_fields("host.record.error")[before..]
            .iter()
            .any(|fields| {
                fields["where"] == "view probe surface"
                    && fields["text"] == "uncaught error: origin-test"
            }),
        "the retired producer error keeps its captured plugin and surface"
    );
}

// contract: view.channel.overflow-closes
#[test]
fn a_retired_queue_overflow_does_not_fail_the_current_view() {
    let channels = ViewChannels::default();
    let retired = channels.register_origin("surface", "probe", 1);
    let current = channels.register_origin("surface", "probe", 2);

    assert!(!accept_view_message(
        &channels,
        "probe",
        "surface",
        &retired,
        r#"{"message":{"event":"view.error","reason":"queue full for probe"}}"#,
    ));
    assert!(
        channels.is_current("surface", &current),
        "a queue overflow from the retired origin leaves its replacement current"
    );
}

// contract: view.call.reply-generation-scoped-cleanup
#[test]
fn a_late_view_reply_cannot_remove_a_replacement_calls_record() {
    let channels = ViewChannels::default();
    channels.register("surface", "probe", 1);
    channels
        .call(
            "surface",
            r#"{"message":{"sok":1,"id":7,"command":"runtime.native.call","params":{}}}"#,
        )
        .expect("the old view call is accepted");
    channels.register("surface", "probe", 2);
    channels
        .call(
            "surface",
            r#"{"message":{"sok":1,"id":7,"command":"runtime.native.call","params":{}}}"#,
        )
        .expect("the replacement view call is accepted");
    assert_eq!(
        channels
            .lock()
            .get("surface")
            .expect("the replacement view remains registered")
            .calls
            .get(&7)
            .map(String::as_str),
        Some("runtime.native.call")
    );

    channels.answer_call("surface", 1, 7);

    assert_eq!(
        channels.end_calls("surface"),
        [("probe".to_string(), "runtime.native.call".to_string())],
        "a reply from the old view removed the replacement call"
    );
}

// contract: view.origin.retired-channel-errors-are-reported
#[test]
fn a_retired_malformed_message_keeps_its_channel_error() {
    let channels = ViewChannels::default();
    let retired = channels.register_origin("surface", "probe", 1);
    let _current = channels.register_origin("surface", "probe", 2);
    let before = buffered_fields("host.record.error").len();

    assert!(!accept_view_message(
        &channels,
        "probe",
        "surface",
        &retired,
        "{malformed",
    ));

    assert!(
        buffered_fields("host.record.error")[before..]
            .iter()
            .any(|fields| {
                fields["where"] == "view channel"
                    && fields["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("surface: view message is not JSON"))
            })
    );
}

// contract: view.origin.retired-channel-errors-are-reported
#[test]
fn a_retired_transport_error_keeps_its_channel_error() {
    let channels = ViewChannels::default();
    let retired = channels.register_origin("surface", "probe", 1);
    let _current = channels.register_origin("surface", "probe", 2);
    let before = buffered_fields("host.record.error").len();

    assert!(!accept_view_message(
        &channels,
        "probe",
        "surface",
        &retired,
        r#"{"error":"native producer failed"}"#,
    ));

    assert!(
        buffered_fields("host.record.error")[before..]
            .iter()
            .any(|fields| fields["where"] == "view channel"
                && fields["text"] == "native producer failed")
    );
}

// contract: view.origin.retired-malformed-envelope-is-reported
#[test]
fn a_retired_malformed_envelope_keeps_its_channel_error() {
    for (value, expected) in [
        (
            r#"{"unexpected":true}"#,
            "surface: view message has neither message nor error",
        ),
        (
            r#"{"message":"not-an-object"}"#,
            "surface: view event is not an object",
        ),
    ] {
        let channels = ViewChannels::default();
        let retired = channels.register_origin("surface", "probe", 1);
        let _current = channels.register_origin("surface", "probe", 2);
        let before = buffered_fields("host.record.error").len();

        assert!(!accept_view_message(
            &channels, "probe", "surface", &retired, value,
        ));

        assert!(
            buffered_fields("host.record.error")[before..]
                .iter()
                .any(|fields| {
                    fields["where"] == "view channel"
                        && fields["text"]
                            .as_str()
                            .is_some_and(|text| text.contains(expected))
                })
        );
    }
}

// contract: view.process-end-precedes-replacement-registration
#[test]
fn a_view_process_end_retires_its_origin_before_replacement_registration() {
    let data = WindowData::default();
    let received = Arc::new(Mutex::new(Vec::<ViewSourceEvent>::new()));
    let destination = received.clone();
    data.view_source_events.install(Channel::new(move |body| {
        let InvokeResponseBody::Json(value) = body else {
            panic!("view source event uses a raw channel payload");
        };
        let event =
            serde_json::from_str(&value).expect("the channel payload is a view source event");
        destination
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event);
        Ok(())
    }));

    let old_generation = data
        .view_source_origins
        .issue_view("probe-surface")
        .unwrap();
    let old_origin =
        data.documents
            .views()
            .register_origin("probe-surface", "probe", old_generation);
    let mut replacement_generation = None;
    retire_view_before_replacement(
        &data,
        "probe-surface",
        "probe",
        &old_origin,
        || {
            let events = received
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            assert_eq!(
                events,
                vec![ViewSourceEvent {
                    name: "view-source-ended".into(),
                    value: serde_json::json!({
                        "plugin": "probe",
                        "surface": "probe-surface",
                        "generation": old_generation
                    }),
                }]
            );
        },
        || {
            assert_eq!(data.view_source_origins.current_view("probe-surface"), None);
            assert_eq!(data.documents.views().generation("probe-surface"), None);
            let replacement = register_view_source(
                &data.view_source_origins,
                data.documents.views(),
                &data.view_source_events,
                "probe-surface",
                "probe",
                super::ViewProject::Unbound,
            )
            .expect("the replacement source is registered");
            replacement_generation = Some(replacement.generation);
        },
    );

    let replacement_generation = replacement_generation.expect("replacement registration ran");
    let events = received
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(
        events,
        vec![
            ViewSourceEvent {
                name: "view-source-ended".into(),
                value: serde_json::json!({
                    "plugin": "probe",
                    "surface": "probe-surface",
                    "generation": old_generation
                }),
            },
            ViewSourceEvent {
                name: "view-process-ended".into(),
                value: serde_json::json!({
                    "surface": "probe-surface",
                    "generation": old_generation
                }),
            },
            ViewSourceEvent {
                name: "view-source-registered".into(),
                value: serde_json::json!({
                    "plugin": "probe",
                    "surface": "probe-surface",
                    "generation": replacement_generation
                }),
            },
        ]
    );
    assert!(replacement_generation > old_generation);
    assert_eq!(
        data.view_source_origins.current_view("probe-surface"),
        Some(replacement_generation)
    );
    assert_eq!(
        data.documents.views().generation("probe-surface"),
        Some(replacement_generation)
    );
}

// contract: view.log.refuses-another-generation
#[test]
fn a_runtime_log_of_another_generation_is_an_error_naming_both() {
    let channels = ViewChannels::default();
    let old_origin = channels.register_origin("surface", "probe", 1);
    channels
        .dispatch(
            "surface",
            r#"{"message":{"event":"view.ready","plugin":"probe","document":"doc-old","time_origin":1791948729050}}"#,
        )
        .expect("the old page is ready");
    let call = match channels.dispatch(
        "surface",
        r#"{"message":{"sok":1,"id":19,"command":"runtime.log","params":{"action":"clock"}}}"#,
    ) {
        Ok(super::ViewDispatch::Log(call)) => call,
        other => panic!("runtime.log did not select the direct writer: {other:?}"),
    };
    assert!(channels.is_current_log_source(&call, &old_origin));

    let replacement = channels.register_origin("surface", "probe", 2);
    channels
        .dispatch(
            "surface",
            r#"{"message":{"event":"view.ready","plugin":"probe","document":"doc-new","time_origin":1791948729051}}"#,
        )
        .expect("the replacement page is ready");
    assert!(!channels.is_current_log_source(&call, &replacement));
    assert_eq!(
        channels.log_refusal(&call).as_deref(),
        Some(
            "surface: runtime.log of plugin probe generation 1: the view of surface has plugin probe generation 2"
        ),
        "the refusal names the plugin and generation of the call and of the view"
    );
}
