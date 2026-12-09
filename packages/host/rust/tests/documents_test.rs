//! Checks the owning surface check of document region requests and the document region list of a window.

use serde_json::{Value, json};
use std::cell::RefCell;
use std::time::{Duration, Instant};

use soksak_host::documents::{
    Documents, Key, Report, Request, StreamEffect, Streams, ViewChannels, check, go_action,
    parse_boxes, parse_report, remove_surface_for_reload, remove_view_regions, stream_ack_refusal,
};
use soksak_host::images::Images;
use soksak_host::view_lifecycle::{
    ViewLifecycle, is_queue_full, view_process_ended_event, view_stop_reason, view_stopped_event,
};

fn request(surface: &str, document: &str) -> Request {
    serde_json::from_value(serde_json::json!({"surface": surface, "document": document})).unwrap()
}

fn key(surface: &str, name: &str) -> Key {
    (surface.to_string(), name.to_string())
}

// contract: document.process-label
#[test]
fn the_process_label_names_the_plugin_and_the_region() {
    assert_eq!(
        soksak_host::documents::process_label("reader", ""),
        "soksak://plugin/reader"
    );
    assert_eq!(
        soksak_host::documents::process_label("reader", "studio"),
        "soksak://plugin/reader/studio"
    );
}

// contract: documents.request.accepts-own-surface, documents.request.rejects-foreign-or-missing-caller, documents.request.rejects-invalid-names
#[test]
fn document_requests_belong_to_the_calling_surface() {
    assert_eq!(
        check(Some("tab-1"), &request("tab-1", "page")),
        Ok(key("tab-1", "page"))
    );
    for caller in [None, Some("tab-2")] {
        let error = check(caller, &request("tab-1", "page")).unwrap_err();
        assert!(error.contains("not surface"), "caller {caller:?}: {error}");
    }
    for name in ["", "Page", "-page", "a/b", &"a".repeat(65)] {
        assert!(
            check(Some("tab-1"), &request("tab-1", name)).is_err(),
            "name {name:?} was accepted"
        );
    }
}

// contract: documents.request.ignores-placement-fields, documents.request.url-and-action-default-empty
#[test]
fn document_request_does_not_expose_individual_placement() {
    let request: Request = serde_json::from_str(
        r#"{"surface":"tab-1","document":"page","left":1.5,"top":2,"right":3,"bottom":4,"visible":true}"#,
    )
    .unwrap();
    assert_eq!(
        (request.surface.as_str(), request.document.as_str()),
        ("tab-1", "page")
    );
    assert!(request.url.is_empty());
    assert!(request.action.is_empty());
}

// contract: documents.registry.rejects-duplicate-reservation, documents.registry.reserved-name-is-not-attached, documents.registry.set-attaches-reserved-name, documents.registry.lists-names-by-handle, documents.registry.surface-close-removes-only-its-documents, documents.registry.rejects-set-after-surface-removed, documents.registry.remove-reserved-returns-empty, documents.registry.remove-attached-returns-handle-once
#[test]
fn documents_reserve_names_and_close_with_their_surface() {
    let docs = Documents::default();
    let (one, two, other) = (
        key("tab-1", "page"),
        key("tab-1", "side"),
        key("tab-2", "page"),
    );
    for k in [&one, &two, &other] {
        docs.reserve(k).unwrap();
    }
    assert!(docs.reserve(&one).unwrap_err().contains("already attached"));
    assert!(
        docs.get(&one).is_err(),
        "a reserved name is not an attached document"
    );
    assert!(docs.set(&one, 1) && docs.set(&two, 2) && docs.set(&other, 3));
    assert_eq!(docs.get(&one), Ok(1));
    let names = docs.names();
    assert_eq!(names.len(), 3);
    assert_eq!(names.get(&3), Some(&other));
    assert_eq!(docs.all().len(), 3);

    let mut removed = docs.remove_surface("tab-1");
    removed.sort();
    assert_eq!(removed, vec![1, 2]);
    assert!(
        docs.get(&one).is_err(),
        "a document of a removed surface remains"
    );
    assert_eq!(
        docs.get(&other),
        Ok(3),
        "another surface's document was removed"
    );
    assert!(
        !docs.set(&one, 1),
        "a document created after its surface was removed was accepted"
    );

    docs.reserve(&two).unwrap();
    assert_eq!(docs.remove(&two), Ok(0));
    assert_eq!(docs.remove(&other), Ok(3));
    assert!(
        docs.remove(&other).is_err(),
        "a detached name was removed twice"
    );
}

// contract: documents.request.zoom-must-be-finite-positive
#[test]
fn document_zoom_must_be_a_finite_positive_factor() {
    for body in [
        r#"{"surface":"s","document":"d"}"#,
        r#"{"surface":"s","document":"d","zoom":0}"#,
        r#"{"surface":"s","document":"d","zoom":-1}"#,
    ] {
        let request: Request = serde_json::from_str(body).unwrap();
        assert!(request.zoom_factor().is_err(), "{body}: zoom was accepted");
    }
    let request: Request =
        serde_json::from_str(r#"{"surface":"tab-1","document":"page","zoom":1.25}"#).unwrap();
    assert_eq!(request.zoom_factor(), Ok(1.25));
}

// contract: documents.request.entry-requires-offset
#[test]
fn document_entry_requires_a_non_zero_offset() {
    for body in [
        r#"{"surface":"s","document":"d","action":"entry"}"#,
        r#"{"surface":"s","document":"d","action":"entry","offset":0}"#,
        r#"{"surface":"s","document":"d","action":"back","offset":1}"#,
        r#"{"surface":"s","document":"d","action":"home"}"#,
    ] {
        let request: Request = serde_json::from_str(body).unwrap();
        assert!(
            go_action(&request).is_err(),
            "{body}: the request was accepted"
        );
    }
    let request: Request =
        serde_json::from_str(r#"{"surface":"s","document":"d","action":"entry","offset":-2}"#)
            .unwrap();
    assert_eq!(go_action(&request), Ok((4, -2)));
    let request: Request =
        serde_json::from_str(r#"{"surface":"s","document":"d","action":"stop"}"#).unwrap();
    assert_eq!(go_action(&request), Ok((3, 0)));
}

fn stream_key(surface: &str, name: &str) -> Key {
    key(surface, name)
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

// contract: document.stream.subscribe-rejects-unknown-stream
#[test]
fn stream_subscribe_rejects_an_unknown_stream() {
    let streams = Streams::default();
    let error = streams
        .subscribe(&stream_key("tab-1", "page"), "pixels")
        .unwrap_err();
    assert_eq!(error, r#"unknown document stream "pixels""#);
}

// contract: document.stream.unsubscribe-rejects-unknown-handle
#[test]
fn stream_unsubscribe_rejects_a_handle_of_another_document() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    let (handle, _, _) = streams.subscribe(&page, "elements").unwrap();
    let error = streams
        .unsubscribe(&stream_key("tab-1", "side"), handle)
        .unwrap_err();
    assert_eq!(
        error,
        format!(r#"document stream handle {handle} is not subscribed to document "side""#)
    );
    assert!(streams.unsubscribe(&page, handle + 100).is_err());
}

/// The stream message of native with a request entry for each url.
fn request_entries(urls: impl IntoIterator<Item = String>) -> String {
    let entries: Vec<Value> = urls.into_iter().map(|url| json!({"url": url})).collect();
    json!({"stream": "requests", "message": {"type": "entries", "entries": entries}}).to_string()
}

/// The urls e<first> to e<last - 1>.
fn numbered(first: usize, last: usize) -> impl Iterator<Item = String> {
    (first..last).map(|i| format!("e{i}"))
}

// contract: document.stream.first-on-last-off
#[test]
fn stream_turns_element_collection_on_at_the_first_subscription_and_off_at_the_last() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    let (first, effects, _) = streams.subscribe(&page, "elements").unwrap();
    assert_eq!(
        effects,
        vec![StreamEffect {
            key: page.clone(),
            stream: "elements".into(),
            on: true
        }]
    );
    let (second, effects, _) = streams.subscribe(&page, "elements").unwrap();
    assert!(effects.is_empty());
    assert_eq!(streams.subscribers(&page, "elements"), 2);
    assert!(streams.unsubscribe(&page, first).unwrap().is_empty());
    let effects = streams.unsubscribe(&page, second).unwrap();
    assert_eq!(
        effects,
        vec![StreamEffect {
            key: page.clone(),
            stream: "elements".into(),
            on: false
        }]
    );
    assert_eq!(streams.subscribers(&page, "elements"), 0);
}

// contract: document.stream.native-refusal-rejects-subscription
#[test]
fn stream_abandoned_subscription_is_not_kept() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    let (handle, _, _) = streams.subscribe(&page, "elements").unwrap();
    streams.abandon(handle);
    assert_eq!(streams.subscribers(&page, "elements"), 0);
    assert!(streams.unsubscribe(&page, handle).is_err());
}

// contract: document.stream.attach-starts-request-collection
#[test]
fn stream_attach_creates_the_request_log_and_turns_its_collection_on() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    assert_eq!(
        streams.subscribe(&page, "requests").unwrap_err(),
        r#"document "page" has no request log"#
    );
    assert_eq!(
        streams.attach(&page).unwrap(),
        vec![StreamEffect {
            key: page.clone(),
            stream: "requests".into(),
            on: true
        }]
    );
    assert_eq!(streams.log_state(&page), Some((0, 0)));
    assert_eq!(
        streams.attach(&page).unwrap_err(),
        r#"document "page" already has a request log"#
    );
}

// contract: document.stream.request-log-lives-with-the-region
#[test]
fn stream_request_log_outlives_the_subscriptions_of_the_region() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    streams.attach(&page).unwrap();
    let (handle, _, _) = streams.subscribe(&page, "requests").unwrap();
    streams
        .deliver(&page, &request_entries(numbered(0, 250)))
        .unwrap();
    streams.unsubscribe(&page, handle).unwrap();
    assert_eq!(
        streams.log_state(&page),
        Some((200, 50)),
        "the end of the last subscription changed the request log"
    );
    let (_, _, initial) = streams.subscribe(&page, "requests").unwrap();
    let replay = initial.expect("a requests subscription receives its log");
    assert_eq!(replay["dropped"], 50);
    let entries = replay["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 200);
    assert_eq!(entries[0], json!({"url": "e50"}));
    assert_eq!(entries[199], json!({"url": "e249"}));
}

// contract: document.stream.request-log-lives-with-the-region
#[test]
fn stream_request_log_keeps_the_entries_that_arrive_without_a_subscription() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    streams.attach(&page).unwrap();
    let result = streams
        .deliver(&page, &request_entries(["navigation".into(), "a".into()]))
        .unwrap();
    assert!(result.deliveries.is_empty());
    assert_eq!(streams.log_state(&page), Some((2, 0)));
    let (_, _, initial) = streams.subscribe(&page, "requests").unwrap();
    assert_eq!(
        initial,
        Some(
            json!({"type": "entries", "entries": [{"url": "navigation"}, {"url": "a"}], "dropped": 0})
        )
    );
}

// contract: document.stream.request-subscription-changes-no-collection
#[test]
fn stream_requests_subscription_of_a_region_with_elements_subscription_posts_no_entry_again() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    streams.attach(&page).unwrap();
    streams.subscribe(&page, "elements").unwrap();
    let (handle, effects, _) = streams.subscribe(&page, "requests").unwrap();
    assert!(
        effects.is_empty(),
        "a requests subscription changed a collection: {effects:?}"
    );
    streams
        .deliver(&page, &request_entries(numbered(0, 210)))
        .unwrap();
    let effects = streams.unsubscribe(&page, handle).unwrap();
    assert!(
        effects.is_empty(),
        "the end of the requests subscription turned the collection off: {effects:?}"
    );
    let (_, effects, initial) = streams.subscribe(&page, "requests").unwrap();
    assert!(
        effects.is_empty(),
        "a new requests subscription turned the collection on, so the document posts its entries again: {effects:?}"
    );
    assert_eq!(streams.log_state(&page), Some((200, 10)));
    let replay = initial.expect("a requests subscription receives its log");
    assert_eq!(replay["dropped"], 10);
    assert_eq!(
        replay["entries"].as_array().unwrap()[0],
        json!({"url": "e10"})
    );
}

// contract: document.stream.page-load-removes-subscriptions, document.stream.region-close-removes-subscriptions
#[test]
fn stream_removal_ends_subscriptions_and_releases_the_log() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    let side = stream_key("tab-1", "side");
    let other = stream_key("tab-2", "page");
    for k in [&page, &side, &other] {
        streams.attach(k).unwrap();
        for stream in ["elements", "requests"] {
            streams.subscribe(k, stream).unwrap();
        }
    }
    streams.remove_surface("tab-1");
    for k in [&page, &side] {
        for stream in ["elements", "requests"] {
            assert_eq!(streams.subscribers(k, stream), 0);
        }
        assert_eq!(streams.log_state(k), None);
    }
    assert_eq!(streams.subscribers(&other, "requests"), 1);
    assert_eq!(streams.log_state(&other), Some((0, 0)));
    streams.remove_region(&other);
    assert_eq!(streams.subscribers(&other, "requests"), 0);
    assert_eq!(streams.log_state(&other), None);
    // An entry that arrives after the removal of the region has no log to enter.
    let result = streams
        .deliver(&other, &request_entries(["a".into()]))
        .unwrap();
    assert!(result.deliveries.is_empty());
    assert_eq!(streams.log_state(&other), None);
    assert_eq!(
        streams.subscribe(&other, "requests").unwrap_err(),
        r#"document "page" has no request log"#
    );
}

// contract: document.stream.request-log-replays-with-dropped
#[test]
fn stream_request_log_replays_its_last_entries_with_the_dropped_count() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    streams.attach(&page).unwrap();
    streams.subscribe(&page, "requests").unwrap();
    let result = streams
        .deliver(&page, &request_entries(numbered(0, 250)))
        .unwrap();
    assert_eq!(result.deliveries.len(), 1);
    assert!(!result.ack);
    assert_eq!(streams.log_state(&page), Some((200, 50)));
    let (_, _, initial) = streams.subscribe(&page, "requests").unwrap();
    let replay = initial.expect("a requests subscription receives its log");
    assert_eq!(replay["type"], "entries");
    assert_eq!(replay["dropped"], 50);
    let entries = replay["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 200);
    assert_eq!(entries[0], json!({"url": "e50"}));
    assert_eq!(entries[199], json!({"url": "e249"}));
    let result = streams
        .deliver(&page, &request_entries(["e250".into()]))
        .unwrap();
    assert_eq!(result.deliveries.len(), 2);
    assert_eq!(
        result.deliveries[1].message,
        json!({"type": "entries", "entries": [{"url": "e250"}], "dropped": 51})
    );
}

// contract: document.stream.reset-clears-request-log
#[test]
fn stream_reset_clears_the_request_log() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    streams.attach(&page).unwrap();
    streams.subscribe(&page, "requests").unwrap();
    streams
        .deliver(&page, &request_entries(numbered(0, 250)))
        .unwrap();
    assert_eq!(streams.log_state(&page), Some((200, 50)));
    let result = streams
        .deliver(&page, r#"{"stream":"requests","message":{"type":"reset"}}"#)
        .unwrap();
    assert_eq!(result.deliveries.len(), 1);
    assert_eq!(result.deliveries[0].message, json!({"type": "reset"}));
    assert_eq!(streams.log_state(&page), Some((0, 0)));
    let (_, _, initial) = streams.subscribe(&page, "requests").unwrap();
    assert_eq!(
        initial,
        Some(json!({"type": "entries", "entries": [], "dropped": 0}))
    );
}

// contract: document.stream.delivers-to-subscribing-surface-only
#[test]
fn stream_messages_reach_only_the_subscriptions_of_their_stream() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    let other = stream_key("tab-2", "page");
    for k in [&page, &other] {
        streams.attach(k).unwrap();
    }
    let (requests, _, _) = streams.subscribe(&page, "requests").unwrap();
    let (elements, _, _) = streams.subscribe(&page, "elements").unwrap();
    let (foreign, _, _) = streams.subscribe(&other, "requests").unwrap();
    let result = streams
        .deliver(
            &page,
            r#"{"stream":"requests","message":{"type":"entries","entries":[{"url":"a"}]}}"#,
        )
        .unwrap();
    assert_eq!(result.deliveries.len(), 1);
    assert_eq!(result.deliveries[0].surface, "tab-1");
    assert_eq!(result.deliveries[0].handle, requests);
    assert!(result.deliveries[0].handle != elements && result.deliveries[0].handle != foreign);
}

// contract: document.stream.snapshot-acknowledged-after-delivery
#[test]
fn stream_snapshot_is_acknowledged_after_its_delivery() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    let (handle, _, _) = streams.subscribe(&page, "elements").unwrap();
    let snapshot = r#"{"stream":"elements","message":{"type":"snapshot","seq":3,"nodes":[{"depth":0,"tag":"html","id":"","class":""}],"total":1,"truncated":false}}"#;
    let result = streams.deliver(&page, snapshot).unwrap();
    assert!(result.ack);
    assert_eq!(result.seq, 3);
    assert_eq!(result.deliveries.len(), 1);
    assert_eq!(result.deliveries[0].handle, handle);
    assert_eq!(
        result.deliveries[0].message,
        json_of(
            r#"{"type":"snapshot","seq":3,"nodes":[{"depth":0,"tag":"html","id":"","class":""}],"total":1,"truncated":false}"#
        )
    );
    streams.unsubscribe(&page, handle).unwrap();
    let result = streams
        .deliver(
            &page,
            r#"{"stream":"elements","message":{"type":"snapshot","seq":4,"nodes":[],"total":0,"truncated":false}}"#,
        )
        .unwrap();
    assert!(result.ack);
    assert_eq!(result.seq, 4);
    assert!(result.deliveries.is_empty());
}

// contract: document.stream.rejects-unknown-message
#[test]
fn stream_rejects_invalid_messages() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    streams.subscribe(&page, "elements").unwrap();
    for (body, want) in [
        ("not json", "document stream message is not JSON"),
        (
            r#"{"stream":"pixels","message":{"type":"reset"}}"#,
            r#"unknown document stream "pixels""#,
        ),
        (
            r#"{"stream":"requests","message":{"type":"pixels"}}"#,
            r#"document stream "requests" sent an unknown message type "pixels""#,
        ),
        (
            r#"{"stream":"elements","message":{"type":"snapshot"}}"#,
            r#"document stream "elements" snapshot has no seq"#,
        ),
    ] {
        assert_eq!(
            streams.deliver(&page, body).err().as_deref(),
            Some(want),
            "{body}"
        );
    }
}

// contract: document.stream.ack-refusal-names-seq
#[test]
fn stream_ack_refusal_names_the_document_stream_and_seq() {
    assert_eq!(
        stream_ack_refusal(&stream_key("tab-1", "page"), "elements", 7),
        r#"document "page" stream elements: seq 7 was not sent"#
    );
}

// contract: document.stream.window-close-removes-subscriptions
#[test]
fn stream_closed_window_releases_the_request_log() {
    let streams = Streams::default();
    let page = stream_key("tab-1", "page");
    streams.attach(&page).unwrap();
    streams.subscribe(&page, "requests").unwrap();
    streams
        .deliver(&page, &request_entries(["a".into()]))
        .unwrap();
    // The close of a window removes each of its surfaces with their regions.
    streams.remove_surface("tab-1");
    assert_eq!(streams.subscribers(&page, "requests"), 0);
    assert_eq!(streams.log_state(&page), None);
}

// contract: document.stream.page-load-removes-subscriptions
#[test]
fn a_new_page_document_removes_the_subscriptions_of_its_surface() {
    let documents = Documents::default();
    let streams = Streams::default();
    let (page, side, other) = (
        stream_key("tab-1", "page"),
        stream_key("tab-1", "side"),
        stream_key("tab-2", "page"),
    );
    for (k, handle) in [(&page, 1), (&side, 2), (&other, 3)] {
        documents.reserve(k).unwrap();
        streams.attach(k).unwrap();
        assert!(documents.set(k, handle));
        for stream in ["elements", "requests"] {
            streams.subscribe(k, stream).unwrap();
        }
    }
    let mut closed = remove_surface_for_reload(
        &documents,
        &streams,
        &soksak_host::program_run::ProgramRuns::new(),
        "tab-1",
    );
    closed.sort();
    assert_eq!(closed, vec![1, 2]);
    for k in [&page, &side] {
        for stream in ["elements", "requests"] {
            assert_eq!(
                streams.subscribers(k, stream),
                0,
                "{k:?} {stream} kept a subscription after its page loaded a new document"
            );
        }
    }
    assert_eq!(streams.subscribers(&other, "requests"), 1);
    assert_eq!(streams.subscribers(&other, "elements"), 1);
    assert!(documents.get(&page).is_err());
    assert_eq!(documents.get(&other), Ok(3));
}

// contract: document.stream.process-end-removes-subscriptions
#[test]
fn a_page_process_end_removes_every_subscription_of_the_page() {
    let streams = Streams::default();
    let (first, second) = (stream_key("tab-1", "page"), stream_key("tab-2", "page"));
    for k in [&first, &second] {
        streams.attach(k).unwrap();
    }
    streams.subscribe(&first, "requests").unwrap();
    streams.subscribe(&second, "elements").unwrap();
    streams
        .deliver(&first, &request_entries(["a".into()]))
        .unwrap();
    // The regions stay until the page loads again, so they keep their request collection and their request log.
    assert_eq!(
        streams.remove_page(),
        vec![StreamEffect {
            key: second.clone(),
            stream: "elements".to_string(),
            on: false,
        }]
    );
    assert_eq!(streams.subscribers(&first, "requests"), 0);
    assert_eq!(streams.subscribers(&second, "elements"), 0);
    assert_eq!(streams.log_state(&first), Some((1, 0)));
    assert_eq!(streams.log_state(&second), Some((0, 0)));
}

// contract: documents.query.reply-is-the-region-report
#[test]
fn document_query_reply_is_the_region_report() {
    assert_eq!(
        parse_report("page", r#"{"media":true,"capture":true,"form":false}"#),
        Ok(Report {
            media: true,
            capture: true,
            form: false
        })
    );
    assert_eq!(
        parse_report("page", r#"{"error":"the document region is closed"}"#),
        Err("document page: the document region is closed".into())
    );
    for reply in [
        r#"{"media":"playing","capture":false,"form":false}"#,
        r#"{"media":false,"capture":false}"#,
        "not json",
    ] {
        assert_eq!(
            parse_report("page", reply),
            Err(format!(
                "document page answered an invalid query reply: {reply}"
            ))
        );
    }
}

// contract: documents.request.interaction-state-must-not-be-empty
#[test]
fn document_interaction_state_must_not_be_empty() {
    let absent = request("s", "d");
    assert_eq!(absent.restore_state(), Ok(None));
    let empty: Request =
        serde_json::from_str(r#"{"surface":"s","document":"d","interactionState":""}"#).unwrap();
    assert_eq!(
        empty.restore_state(),
        Err("document interactionState must not be empty".into())
    );
    let state: Request =
        serde_json::from_str(r#"{"surface":"s","document":"d","interactionState":"AAAA"}"#)
            .unwrap();
    assert_eq!(state.restore_state(), Ok(Some("AAAA")));
}

// contract: view.create-loads-page
#[test]
fn a_view_surface_creates_a_view_configuration_and_loads_its_page() {
    // The view is created with the channel script, and the page is loaded from soksak://<plugin>/<page> right after creation.
    let created = std::cell::RefCell::new(Vec::new());
    let loaded = std::cell::RefCell::new(Vec::new());
    let closed = std::cell::RefCell::new(Vec::new());
    let handle = soksak_host::documents::create_view(
        "channel-script",
        |channel| {
            created.borrow_mut().push(channel.to_string());
            Ok(7)
        },
        |_| Ok(()),
        |document, url| {
            loaded.borrow_mut().push((document, url.to_string()));
            Ok(true)
        },
        |document| {
            closed.borrow_mut().push(document);
            Ok(())
        },
        "probe",
        "ui/page.html",
    )
    .expect("the view is created");
    assert_eq!(handle, 7, "the created view is returned");
    assert_eq!(
        *created.borrow(),
        vec!["channel-script".to_string()],
        "the view configuration is created with the channel script"
    );
    assert_eq!(
        *loaded.borrow(),
        vec![(7, "soksak://probe/ui/page.html".to_string())],
        "the view loads its page at creation"
    );
    assert!(closed.borrow().is_empty(), "a loaded view is not closed");
}

/// One failure of the view creation: the results of the configuration, the load and the close, and the error that
/// create_view returns.
struct ViewFailure {
    step: &'static str,
    configured: Result<(), String>,
    load: Result<bool, String>,
    closing: Result<(), String>,
    want: &'static str,
}

// contract: documents.create.failure-closes-document
#[test]
fn a_failed_configuration_or_load_of_a_view_closes_the_view() {
    // Every failure after the view exists closes it before the error returns, and a failed close is reported with the failure.
    let failures = [
        ViewFailure {
            step: "configure",
            configured: Err("message failed".into()),
            load: Ok(true),
            closing: Ok(()),
            want: "message failed",
        },
        ViewFailure {
            step: "load error",
            configured: Ok(()),
            load: Err("load failed".into()),
            closing: Ok(()),
            want: "load failed",
        },
        ViewFailure {
            step: "load refusal",
            configured: Ok(()),
            load: Ok(false),
            closing: Ok(()),
            want: "view cannot load soksak://probe/ui/page.html",
        },
        ViewFailure {
            step: "close",
            configured: Err("message failed".into()),
            load: Ok(true),
            closing: Err("the view is gone".into()),
            want: "message failed; closing the view: the view is gone",
        },
    ];
    for ViewFailure {
        step,
        configured,
        load,
        closing,
        want,
    } in failures
    {
        let closed = RefCell::new(Vec::new());
        let loaded = RefCell::new(Vec::new());
        let configure_failed = configured.is_err();
        let result = soksak_host::documents::create_view(
            "channel-script",
            |_| Ok(7),
            |_| configured,
            |document, url| {
                loaded.borrow_mut().push((document, url.to_string()));
                load
            },
            |document| {
                closed.borrow_mut().push(document);
                closing
            },
            "probe",
            "ui/page.html",
        );
        assert_eq!(result, Err(want.to_string()), "the failure of {step}");
        assert_eq!(
            *closed.borrow(),
            vec![7],
            "the failure of {step} left the view open"
        );
        assert_eq!(
            loaded.borrow().is_empty(),
            configure_failed,
            "the failure of {step} loads the page only after the configuration"
        );
    }
}

const READY: &str = r#"{"message":{"event":"view.ready","plugin":"probe","document":"doc-1","time_origin":1791948729050}}"#;

// The document-state payload of a view as the native host sends it (docs/spec/native-surfaces.md, document-state): loading is a JSON
// boolean, and navigations counts the navigations that the view has started.
const NATIVE_VIEW_STATE: &str = r#"{"url":"soksak://probe/ui/page.html","title":"probe","loading":false,"progress":1,"canGoBack":false,"canGoForward":false,"error":null,"scroll":{"x":0,"y":0},"history":{"entries":[],"index":-1},"link":"","navigations":1}"#;

// contract: view.channel.progress-keeps-ready
// The view reports the progress of its load after its ready message: the navigation is the same, so the ready record stays.
#[test]
fn view_channel_keeps_the_ready_document_through_the_progress_of_its_load() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    // The navigation starts before the page script runs, so its state arrives before the ready message.
    let start = NATIVE_VIEW_STATE.replace(r#""loading":false"#, r#""loading":true"#);
    assert_eq!(channels.state("probe-surface", &start), Ok(()));
    assert_eq!(
        channels.message("probe-surface", READY),
        Ok(true),
        "a ready message makes the view ready"
    );
    let loading = NATIVE_VIEW_STATE.replace(r#""loading":false"#, r#""loading":true"#);
    assert_eq!(channels.state("probe-surface", &loading), Ok(()));
    assert_eq!(
        channels.check_post("probe-surface"),
        Ok(()),
        "the progress of the same navigation keeps the ready record"
    );
}

// contract: view.channel.state-navigations-required
#[test]
fn view_channel_refuses_a_state_without_navigations_and_a_lower_count() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    let without = NATIVE_VIEW_STATE.replace(r#","navigations":1"#, "");
    assert_eq!(
        channels.state("probe-surface", &without),
        Err("probe-surface: view state has no navigations".to_string())
    );
    let two = NATIVE_VIEW_STATE.replace(r#""navigations":1"#, r#""navigations":2"#);
    assert_eq!(channels.state("probe-surface", &two), Ok(()));
    assert_eq!(
        channels.state("probe-surface", NATIVE_VIEW_STATE),
        Err(
            "probe-surface: view state counts 1 navigations, below the 2 counted before"
                .to_string()
        )
    );
}

// contract: view.channel.ready
#[test]
fn view_channel_clears_the_ready_document_when_a_new_navigation_starts() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    let start = NATIVE_VIEW_STATE.replace(r#""loading":false"#, r#""loading":true"#);
    assert_eq!(channels.state("probe-surface", &start), Ok(()));
    assert_eq!(
        channels.message("probe-surface", READY),
        Ok(true),
        "a ready message makes the view ready"
    );
    assert_eq!(channels.check_post("probe-surface"), Ok(()));
    let next = NATIVE_VIEW_STATE
        .replace(r#""loading":false"#, r#""loading":true"#)
        .replace(r#""navigations":1"#, r#""navigations":2"#);
    assert_eq!(channels.state("probe-surface", &next), Ok(()));
    assert_eq!(
        channels.check_post("probe-surface"),
        Err("probe-surface has no ready document".to_string()),
        "a new navigation clears the ready record"
    );
}

// contract: view.channel.state-boolean
#[test]
fn view_channel_accepts_the_native_state_payload_with_a_boolean_loading() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(channels.state("probe-surface", NATIVE_VIEW_STATE), Ok(()));
}

// contract: view.channel.state-numeric-refused
#[test]
fn view_channel_refuses_a_numeric_loading_with_the_surface_and_the_type_error() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    let payload = NATIVE_VIEW_STATE.replace(r#""loading":false"#, r#""loading":1"#);
    let error = channels
        .state("probe-surface", &payload)
        .expect_err("a numeric loading is refused");
    assert!(
        error.starts_with(
            "probe-surface: view state is not JSON: invalid type: integer `1`, expected a boolean"
        ),
        "error text: {error}"
    );
}

// contract: view.channel.post-before-ready
#[test]
fn view_channel_refuses_a_post_before_ready_with_its_text() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(
        channels.check_post("probe-surface"),
        Err("probe-surface has no ready document".to_string())
    );
}

// contract: view.channel.queue-full
#[test]
fn view_channel_reports_queue_full_and_foreign_frame_with_their_reasons() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(
        channels.message(
            "probe-surface",
            r#"{"message":{"event":"view.error","plugin":"probe","reason":"queue full for probe"}}"#
        ),
        Err("queue full for probe".to_string())
    );
    assert_eq!(
        channels.message(
            "probe-surface",
            r#"{"error":"the view channel message comes from a frame that is not the main frame"}"#
        ),
        Err("the view channel message comes from a frame that is not the main frame".to_string())
    );
}

/// Returns the instant that is the given number of seconds after start, so each failure of a test has a fixed time.
fn seconds_after(start: Instant, seconds: u64) -> Instant {
    start + Duration::from_secs(seconds)
}

// contract: view.restart.limit
#[test]
fn view_restart_stops_at_the_fourth_failure_within_the_window() {
    // The failures are passed with their instants, so the window is measured without a timer.
    let lifecycle = ViewLifecycle::default();
    let start = Instant::now();
    let spec = lifecycle.track(
        "probe-surface",
        7,
        "probe",
        "ui/page.html",
        true,
        Default::default(),
    );
    assert_eq!(
        spec.surface_handle, 7,
        "the record keeps the native surface of the view"
    );
    assert_eq!(
        lifecycle.spec("probe-surface").map(|kept| kept.page),
        Some("ui/page.html".to_string()),
        "the record of the view is kept for the restart"
    );
    assert!(
        lifecycle.fail("probe-surface", start),
        "the first failure restarts the view"
    );
    assert!(
        lifecycle.fail("probe-surface", seconds_after(start, 60)),
        "the second failure restarts the view"
    );
    assert!(
        lifecycle.fail("probe-surface", seconds_after(start, 120)),
        "the third failure restarts the view"
    );
    assert!(
        !lifecycle.fail("probe-surface", seconds_after(start, 180)),
        "the fourth failure within 300 seconds stops the restarts"
    );
    assert!(lifecycle.is_stopped("probe-surface"));
    assert!(
        !lifecycle.fail("probe-surface", seconds_after(start, 190)),
        "a stopped surface records no restart"
    );
    lifecycle.forget("probe-surface");
    assert!(
        !lifecycle.is_stopped("probe-surface"),
        "a removed surface clears its stop, so the reopened tab starts with no failure"
    );
    assert!(
        lifecycle.fail("probe-surface", seconds_after(start, 200)),
        "the reopened view restarts after a failure"
    );
}

// contract: view.restart.restores-state
#[test]
fn view_restart_keeps_the_surface_and_plugin_of_its_record() {
    let lifecycle = ViewLifecycle::default();
    let start = Instant::now();
    lifecycle.track(
        "probe-surface",
        7,
        "probe",
        "ui/page.html",
        true,
        Default::default(),
    );
    assert!(
        lifecycle.fail("probe-surface", start),
        "the failure restarts the view"
    );
    let spec = lifecycle
        .spec("probe-surface")
        .expect("the record of the view is kept for the restart");
    assert_eq!(
        spec.surface_handle, 7,
        "the restart creates the view on the native surface of its record"
    );
    assert_eq!(
        spec.plugin, "probe",
        "the restart keeps the plugin of the view"
    );
}

// contract: view.restart.limit-shows-error
// Each process end sends view-process-ended (native-surfaces.md, process end), so the failures before the fourth send no
// view-stopped event, and only the fourth failure sends one, once.
#[test]
fn view_stop_event_is_sent_once_at_the_fourth_failure() {
    let lifecycle = ViewLifecycle::default();
    let start = Instant::now();
    lifecycle.track(
        "probe-surface",
        7,
        "probe",
        "ui/page.html",
        true,
        Default::default(),
    );
    for offset in [0, 10, 20] {
        assert!(
            lifecycle.fail("probe-surface", seconds_after(start, offset)),
            "the failure at {offset} seconds restarts the view and sends no view-stopped event"
        );
    }
    assert!(
        !lifecycle.fail("probe-surface", seconds_after(start, 30)),
        "the fourth failure stops the restarts, which sends the view-stopped event"
    );
    let event = view_stopped_event("probe-surface", "probe", false);
    assert_eq!(
        event["surface"], "probe-surface",
        "the stop event names the surface"
    );
    assert_eq!(
        event["reason"],
        view_stop_reason("probe-surface", false),
        "the stop event carries the stop reason"
    );
}

// contract: view.restart.limit-shows-dialog-error
// The stop reason of a dialog surface, a view whose start value dialog is set, states that the view is created again when its dialog is
// opened again, and a tab whose id starts with dialog/ has the reason of a tab (docs/spec/plugins.md#dialogs).
#[test]
fn view_stop_reason_of_a_dialog_names_the_dialog() {
    assert_eq!(
        view_stop_reason("dialog/main/probe/edit", true),
        "the view failed 4 times within 300 seconds and is created again when its dialog is opened again"
    );
    assert_eq!(
        view_stop_reason("dialog/x/y/z", false),
        "the view failed 4 times within 300 seconds and is created again when its tab is reopened",
        "a tab of the form of a dialog id has the reason of a tab"
    );
    assert_eq!(
        view_stopped_event("dialog/main/probe/edit", "probe", true)["reason"],
        "the view failed 4 times within 300 seconds and is created again when its dialog is opened again",
        "the stop event of a dialog carries the dialog reason"
    );
}

// contract: view.restart.limit-shows-service-error
// The stop reason of a service states that the view is created again when core.service.reload runs (docs/spec/plugins.md#services).
#[test]
fn view_stop_reason_of_a_service_names_the_reload() {
    assert_eq!(
        view_stop_reason("service/main/probe", false),
        "the view failed 4 times within 300 seconds and is created again when core.service.reload runs"
    );
}

// contract: view.restart.limit-shows-error
#[test]
fn view_stop_event_names_the_surface_plugin_and_reason() {
    assert_eq!(
        view_stop_reason("probe-surface", false),
        "the view failed 4 times within 300 seconds and is created again when its tab is reopened"
    );
    let event = view_stopped_event("probe-surface", "probe", false);
    assert_eq!(
        event["surface"], "probe-surface",
        "the event names the surface"
    );
    assert_eq!(event["plugin"], "probe", "the event names the plugin");
    assert_eq!(
        event["reason"],
        view_stop_reason("probe-surface", false),
        "the event carries the stop reason"
    );
}

// contract: view.channel.overflow-closes
#[test]
fn view_channel_overflow_is_the_queue_full_reason_that_closes_the_view() {
    let channels = ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    let reason = channels
        .message(
            "probe-surface",
            r#"{"message":{"event":"view.error","plugin":"probe","reason":"queue full for probe"}}"#,
        )
        .expect_err("a queue full report is an error of the view");
    assert!(
        is_queue_full(&reason),
        "the queue full reason closes the view: {reason}"
    );
    assert!(
        !is_queue_full("the view channel message comes from a frame that is not the main frame"),
        "a foreign frame message does not close the view"
    );
}

// contract: view.call.forward
#[test]
fn view_call_request_is_forwarded_with_its_plugin_and_surface() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(
        channels.call(
            "probe-surface",
            r#"{"message":{"sok":1,"id":7,"command":"tab.state.read","params":{"a":1}}}"#
        ),
        Ok(Some(json!({
            "surface": "probe-surface",
            "plugin": "probe",
            "id": 7,
            "command": "tab.state.read",
            "params": {"a": 1}
        }))),
        "a call request is forwarded with its surface and plugin"
    );
    assert_eq!(
        channels.call("probe-surface", READY),
        Ok(None),
        "a ready message is not a call"
    );
}

// contract: view.call.forward
#[test]
fn view_call_request_carries_the_cids_of_its_cause_and_refuses_invalid_ones() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(
        channels.call(
            "probe-surface",
            r#"{"message":{"sok":1,"id":8,"command":"demo.run","params":{"x":1},"cids":["p1700000000000.3"]}}"#
        ),
        Ok(Some(json!({
            "surface": "probe-surface",
            "plugin": "probe",
            "id": 8,
            "command": "demo.run",
            "params": {"x": 1},
            "cids": ["p1700000000000.3"]
        }))),
        "a call request carries the cids of its cause"
    );
    assert_eq!(
        channels.call(
            "probe-surface",
            r#"{"message":{"sok":1,"id":9,"command":"demo.run","params":null,"cids":["p1.7\"x"]}}"#
        ),
        Err("probe-surface: view call 9 cids must be non-empty strings without a quote, a backslash or a control character".to_string()),
        "a cid that a line cannot hold is refused"
    );
    // A null cids member is not the absent member: the spec defines only an omitted list, so null is refused like any other non-list.
    assert_eq!(
        channels.call(
            "probe-surface",
            r#"{"message":{"sok":1,"id":11,"command":"demo.run","params":null,"cids":null}}"#
        ),
        Err("probe-surface: view call 11 cids must be non-empty strings without a quote, a backslash or a control character".to_string()),
        "a null cids member is refused"
    );
}

// contract: view.call.reply
#[test]
fn view_call_reply_is_the_channel_message_with_its_id() {
    use soksak_host::documents::{ViewReply, ViewReplyError, view_reply_message};
    let result = ViewReply {
        page: "page-1".into(),
        surface: "probe-surface".to_string(),
        generation: 1,
        id: 7,
        result: Some(json!({"count": 2})),
        error: None,
    };
    assert_eq!(
        view_reply_message(&result),
        Ok(json!({"sok": 1, "id": 7, "result": {"count": 2}}))
    );
    let failed = ViewReply {
        page: "page-1".into(),
        surface: "probe-surface".to_string(),
        generation: 1,
        id: 8,
        result: None,
        error: Some(ViewReplyError {
            code: -32000,
            message: "tab.state is not declared".to_string(),
        }),
    };
    assert_eq!(
        view_reply_message(&failed),
        Ok(
            json!({"sok": 1, "id": 8, "error": {"code": -32000, "message": "tab.state is not declared"}})
        )
    );
    let empty = ViewReply {
        page: "page-1".into(),
        surface: "probe-surface".to_string(),
        generation: 1,
        id: 9,
        result: None,
        error: None,
    };
    assert_eq!(
        view_reply_message(&empty),
        Err("view reply 9 has neither a result nor an error".to_string())
    );
}

// contract: view.channel.ready
#[test]
fn theme_message_carries_the_theme_in_its_data_field() {
    use soksak_host::documents::theme_message;
    let theme = json!({"scheme": "dark", "tokens": {"bg": "#000000"}});
    assert_eq!(
        theme_message(&theme),
        json!({"sok": 1, "event": "theme", "data": {"scheme": "dark", "tokens": {"bg": "#000000"}}}),
        "the theme message carries the theme in its data field, as every event does"
    );
}

// contract: view.command.request
#[test]
fn view_request_message_is_the_host_message_with_its_id_command_and_params() {
    use soksak_host::documents::{ViewRequest, view_request_message};
    let request = ViewRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        id: 7,
        command: "probe.run".to_string(),
        params: Some(json!({"a": 1})),
        caller: json!({"kind": "surface", "surface": "tab-a"}),
        cids: Vec::new(),
    };
    assert_eq!(
        view_request_message(&request),
        Ok(
            json!({"sok": 1, "id": 7, "command": "probe.run", "params": {"a": 1}, "caller": {"kind": "surface", "surface": "tab-a"}})
        ),
        "a request is posted with the sok marker, its id, its command, its params and its caller"
    );
    let no_params = ViewRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        id: 7,
        command: "probe.run".to_string(),
        params: None,
        caller: json!({"kind": "surface", "surface": "tab-a"}),
        cids: Vec::new(),
    };
    assert_eq!(
        view_request_message(&no_params),
        Ok(
            json!({"sok": 1, "id": 7, "command": "probe.run", "params": null, "caller": {"kind": "surface", "surface": "tab-a"}})
        ),
        "a request without params carries null"
    );
    let no_id = ViewRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        id: 0,
        command: "probe.run".to_string(),
        params: None,
        caller: json!({"kind": "surface", "surface": "tab-a"}),
        cids: Vec::new(),
    };
    assert_eq!(
        view_request_message(&no_id),
        Err("view request has no id".to_string())
    );
    let unnamed = ViewRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        id: 8,
        command: String::new(),
        params: None,
        caller: json!({"kind": "surface", "surface": "tab-a"}),
        cids: Vec::new(),
    };
    assert_eq!(
        view_request_message(&unnamed),
        Err("view request 8 has an empty command".to_string())
    );
    // A request without a valid caller is posted to no view (docs/spec/exposure.md#the-caller-of-a-command).
    for caller in [
        json!(null),
        json!({"kind": "surface"}),
        json!({"kind": "surface", "surface": ""}),
        json!({"kind": "core", "surface": "tab-a"}),
        json!({"kind": "tab"}),
    ] {
        let request = ViewRequest {
            surface: "probe-surface".to_string(),
            generation: 1,
            id: 11,
            command: "probe.run".to_string(),
            params: None,
            caller: caller.clone(),
            cids: Vec::new(),
        };
        assert_eq!(
            view_request_message(&request),
            Err("view request 11 has no valid caller".to_string()),
            "the caller {caller} is refused"
        );
    }
    assert!(
        serde_json::from_str::<ViewRequest>(
            r#"{"surface":"probe-surface","generation":1,"id":7,"command":"probe.run","params":null}"#
        )
        .is_err_and(|error| error.to_string().contains("missing field `caller`")),
        "a request without the member caller does not parse"
    );
}

// contract: view.source-generation
#[test]
fn view_commands_reject_generations_above_the_javascript_safe_integer_limit() {
    use soksak_host::documents::{
        ViewEventRequest, ViewReply, ViewRequest, view_event_message, view_reply_message,
        view_request_message,
    };
    let generation = 9_007_199_254_740_992;
    let request = ViewRequest {
        surface: "probe-surface".into(),
        generation,
        id: 7,
        command: "probe.run".into(),
        params: None,
        caller: json!({"kind": "surface", "surface": "tab-a"}),
        cids: Vec::new(),
    };
    let reply = ViewReply {
        page: "page-1".into(),
        surface: "probe-surface".into(),
        generation,
        id: 7,
        result: Some(json!(null)),
        error: None,
    };
    let event = ViewEventRequest {
        surface: "probe-surface".into(),
        generation,
        event: "probe.event".into(),
        data: Some(json!({"status":"items","seq":1})),
    };

    assert_eq!(
        view_request_message(&request),
        Err("view request source generation exceeds the JavaScript safe integer limit".into())
    );
    assert_eq!(
        view_reply_message(&reply),
        Err("view reply source generation exceeds the JavaScript safe integer limit".into())
    );
    assert_eq!(
        view_event_message(&event),
        Err("view event source generation exceeds the JavaScript safe integer limit".into())
    );

    let at_limit = ViewRequest {
        generation: 9_007_199_254_740_991,
        ..request
    };
    assert!(view_request_message(&at_limit).is_ok());
}

// contract: view.command.request
#[test]
fn view_request_message_carries_the_cids_of_its_cause_and_refuses_invalid_ones() {
    use soksak_host::documents::{ViewRequest, view_request_message};
    let caused: ViewRequest = serde_json::from_str(
        r#"{"surface":"probe-surface","generation":1,"id":7,"command":"probe.run","params":{"a":1},"caller":{"kind":"core"},"cids":["p1700000000000.7"]}"#,
    )
    .expect("a request with cids parses");
    assert_eq!(
        view_request_message(&caused),
        Ok(
            json!({"sok": 1, "id": 7, "command": "probe.run", "params": {"a": 1}, "caller": {"kind": "core"}, "cids": ["p1700000000000.7"]})
        ),
        "a request carries the cids of its cause"
    );
    let uncaused: ViewRequest = serde_json::from_str(
        r#"{"surface":"probe-surface","generation":1,"id":7,"command":"probe.run","params":{"a":1},"caller":{"kind":"core"}}"#,
    )
    .expect("a request without cids parses");
    assert_eq!(
        view_request_message(&uncaused),
        Ok(
            json!({"sok": 1, "id": 7, "command": "probe.run", "params": {"a": 1}, "caller": {"kind": "core"}})
        ),
        "a request without a cause has no cids member"
    );
    let invalid: ViewRequest = serde_json::from_str(
        r#"{"surface":"probe-surface","generation":1,"id":8,"command":"probe.run","params":{},"caller":{"kind":"core"},"cids":["p1.7\"x"]}"#,
    )
    .expect("a request with an invalid cid parses");
    assert_eq!(
        view_request_message(&invalid),
        Err("view request 8 cids must be non-empty strings without a quote, a backslash or a control character".to_string()),
        "a cid that a line cannot hold is refused"
    );
}

// contract: view.command.request
#[test]
fn view_reply_is_forwarded_as_a_view_reply_event_with_its_plugin_and_surface() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(
        channels.reply(
            "probe-surface",
            r#"{"message":{"sok":1,"reply":7,"result":{"n":2}}}"#
        ),
        Ok(Some(json!({
            "surface": "probe-surface",
            "plugin": "probe",
            "id": 7,
            "result": {"n": 2}
        }))),
        "a reply with a result is forwarded with its surface, plugin and id"
    );
    assert_eq!(
        channels.reply(
            "probe-surface",
            r#"{"message":{"sok":1,"reply":8,"error":{"code":-32000,"message":"boom"}}}"#
        ),
        Ok(Some(json!({
            "surface": "probe-surface",
            "plugin": "probe",
            "id": 8,
            "error": {"code": -32000, "message": "boom"}
        }))),
        "a reply with an error is forwarded with its error"
    );
    assert_eq!(
        channels.reply("probe-surface", READY),
        Ok(None),
        "a ready message is not a reply"
    );
    for message in [
        r#"{"message":{"reply":"7","result":1}}"#,
        r#"{"message":{"reply":7}}"#,
        r#"{"message":{"reply":7,"result":1,"error":{"code":1,"message":"x"}}}"#,
        r#"{"message":{"reply":7,"error":{"code":1}}}"#,
    ] {
        assert!(
            channels.reply("probe-surface", message).is_err(),
            "an invalid reply is refused: {message}"
        );
    }
}

// contract: view.event.push
#[test]
fn view_event_message_is_the_host_message_with_its_event_and_data() {
    use soksak_host::documents::{ViewEventRequest, view_event_message};
    let event = ViewEventRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        event: "probe.changed".to_string(),
        data: Some(json!({"count": 2})),
    };
    assert_eq!(
        view_event_message(&event),
        Ok(json!({"sok": 1, "event": "probe.changed", "data": {"count": 2}})),
        "an event is posted with the sok marker, its name and its data"
    );
    let null_data = ViewEventRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        event: "probe.changed".to_string(),
        data: Some(Value::Null),
    };
    assert_eq!(
        view_event_message(&null_data),
        Ok(json!({"sok": 1, "event": "probe.changed", "data": null })),
        "a null data is a value and is posted"
    );
    let unnamed = ViewEventRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        event: String::new(),
        data: Some(json!(1)),
    };
    assert_eq!(
        view_event_message(&unnamed),
        Err("view event has an empty event name".to_string())
    );
    let no_data = ViewEventRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        event: "probe.changed".to_string(),
        data: None,
    };
    assert_eq!(
        view_event_message(&no_data),
        Err("view event probe.changed has no data".to_string())
    );
}

// contract: view.status.relay
// A status watch is forwarded as a view call with its command and params, and a status value is posted as a view event with
// its name and data. The host names neither command: it relays both unchanged (docs/spec/native-surfaces.md#view-surfaces).
#[test]
fn view_status_watch_is_forwarded_and_a_status_value_is_posted() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(
        channels.call(
            "probe-surface",
            r#"{"message":{"sok":1,"id":3,"command":"runtime.status.watch","params":{"name":"core.grid"}}}"#
        ),
        Ok(Some(json!({
            "surface": "probe-surface",
            "plugin": "probe",
            "id": 3,
            "command": "runtime.status.watch",
            "params": {"name": "core.grid"}
        }))),
        "a status watch is forwarded as a view call with its params"
    );
    use soksak_host::documents::{ViewEventRequest, view_event_message};
    let value = ViewEventRequest {
        surface: "probe-surface".to_string(),
        generation: 1,
        event: "status".to_string(),
        data: Some(json!({"name": "core.grid", "value": {"tabs": 2}})),
    };
    assert_eq!(
        view_event_message(&value),
        Ok(
            json!({"sok": 1, "event": "status", "data": {"name": "core.grid", "value": {"tabs": 2}}})
        ),
        "a status value is posted as the status event with its name and value"
    );
}

// contract: view.call.cancel
#[test]
fn view_call_cancel_is_forwarded_with_its_plugin_and_surface() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    assert_eq!(
        channels.call("probe-surface", r#"{"message":{"id":7,"cancel":true}}"#),
        Ok(Some(json!({
            "surface": "probe-surface",
            "plugin": "probe",
            "id": 7,
            "cancel": true
        }))),
        "a cancel message is forwarded with its surface and plugin"
    );
}

// contract: view.call.forward
#[test]
fn view_call_invalid_requests_are_errors_not_forwarded() {
    let channels = soksak_host::documents::ViewChannels::default();
    channels.register("probe-surface", "probe", 1);
    for message in [
        r#"{"message":{"id":"7","cancel":true}}"#,
        r#"{"message":{"id":7,"cancel":false}}"#,
        r#"{"message":{"id":7,"cancel":true,"command":"tab.state.read"}}"#,
        r#"{"message":{"command":"tab.state.read"}}"#,
        r#"{"message":{"id":"7","command":"tab.state.read"}}"#,
        r#"{"message":{"id":7,"command":""}}"#,
    ] {
        assert!(
            channels.call("probe-surface", message).is_err(),
            "message {message} is accepted, want an error"
        );
    }
}

// contract: view.regions.close-with-process
// contract: view.process-ended.forgets-regions
#[test]
fn a_view_process_end_sends_the_process_ended_event_of_its_surface() {
    // The page forgets the regions of the surface when this event arrives, so the payload names the surface.
    let event = view_process_ended_event("probe-surface");
    assert_eq!(
        event,
        serde_json::json!({"surface": "probe-surface"}),
        "the process-ended event names the surface"
    );
}

// contract: view.regions.close-with-process
#[test]
fn a_view_process_end_removes_the_regions_of_its_surface() {
    // The view itself is removed before the regions, as view_failed removes it, so only the regions remain to be closed.
    let documents = Documents::default();
    let streams = Streams::default();
    let images = Images::default();
    let document: Key = ("probe-surface".to_string(), "doc".to_string());
    documents.reserve(&document).unwrap();
    assert!(documents.set(&document, 11));
    let other: Key = ("other-surface".to_string(), "doc".to_string());
    documents.reserve(&other).unwrap();
    assert!(documents.set(&other, 13));
    let image = ("probe-surface".to_string(), "picture".to_string());
    images
        .reserve(&image, "probe-surface", "@probe/sidecar")
        .unwrap();
    assert!(images.set(&image, 12));
    let (closed_documents, closed_images) =
        remove_view_regions(&documents, &streams, &images, "probe-surface");
    assert_eq!(
        closed_documents,
        vec![11],
        "the document region of the surface is closed"
    );
    assert_eq!(
        closed_images,
        vec![12],
        "the image region of the surface is closed"
    );
    assert!(
        documents.reserve(&document).is_ok(),
        "the view created again attaches the document region again"
    );
    assert!(
        images
            .reserve(&image, "probe-surface", "@probe/sidecar")
            .is_ok(),
        "the view created again attaches the image region again"
    );
    assert_eq!(
        documents.get(&other),
        Ok(13),
        "the regions of another surface stay"
    );
}

// contract: documents.boxes.reply-is-the-box-report
#[test]
fn document_boxes_reply_is_the_box_report() {
    let boxes = parse_boxes(
        r#"{"total":2,"truncated":false,"boxes":[{"x":10,"y":10,"width":100,"height":20,"style":{"font-size":"13px","color":"rgb(1, 2, 3)"}},{"x":10,"y":40,"width":100,"height":20,"style":{"font-size":"13px","color":"rgb(1, 2, 3)"}}]}"#,
    )
    .unwrap();
    assert_eq!(boxes.total, 2);
    assert!(!boxes.truncated);
    assert_eq!(boxes.boxes.len(), 2);
    let first = &boxes.boxes[0];
    assert_eq!(
        (first.x, first.y, first.width, first.height),
        (10.0, 10.0, 100.0, 20.0)
    );
    assert_eq!(
        first.style.get("font-size").map(String::as_str),
        Some("13px")
    );
    assert_eq!(
        first.style.get("color").map(String::as_str),
        Some("rgb(1, 2, 3)")
    );
    assert_eq!(
        parse_boxes(r#"{"error":"the document region shows no page"}"#),
        Err("the document region shows no page".into())
    );
    assert_eq!(
        parse_boxes(r#"{"error":"selector must not be empty"}"#),
        Err("selector must not be empty".into())
    );
    assert_eq!(
        parse_boxes(r#"{"error":"unknown style property font-siz"}"#),
        Err("unknown style property font-siz".into())
    );
    for reply in [
        r#"{"total":"2","truncated":false,"boxes":[]}"#,
        r#"{"total":2,"truncated":false}"#,
        "not json",
    ] {
        assert_eq!(
            parse_boxes(reply),
            Err(format!("document boxes answered an invalid reply: {reply}"))
        );
    }
}
