use super::{SidecarListenRequest, SidecarRoutes, ViewSidecarRouteRequest, view_message};
use crate::arguments::decode;
use serde_json::value::RawValue;
use serde_json::{Value, json};

// contract: sidecar.route.calls
#[test]
fn a_route_call_outside_its_form_is_refused_with_the_field_it_lacks() {
    let listen = |value: Value| {
        decode::<SidecarListenRequest>("request", &value)
            .and_then(SidecarListenRequest::check)
            .map(|_| ())
    };
    assert_eq!(
        listen(json!({"sidecar": "probe", "id": "tab-a", "on": true})),
        Ok(())
    );
    assert_eq!(
        listen(json!({"sidecar": "", "id": "tab-a", "on": true})),
        Err("sidecarListen requires a non-empty sidecar".to_string())
    );
    assert_eq!(
        listen(json!({"sidecar": "probe", "on": true})),
        Err("argument request.id is missing".to_string())
    );
    assert_eq!(
        listen(json!({"sidecar": "probe", "id": "tab-a", "on": 1})),
        Err("argument request.on must be a boolean, not a number".to_string())
    );
    assert_eq!(
        listen(json!(true)),
        Err("argument request must be an object, not a boolean".to_string())
    );
    let route = |value: Value| {
        decode::<ViewSidecarRouteRequest>("request", &value)
            .and_then(ViewSidecarRouteRequest::check)
            .map(|_| ())
    };
    assert_eq!(
        route(
            json!({"surface": "tab-a", "generation": 3, "sidecar": "probe", "id": "tab-a", "on": false})
        ),
        Ok(())
    );
    assert_eq!(
        route(
            json!({"surface": "", "generation": 3, "sidecar": "probe", "id": "tab-a", "on": true})
        ),
        Err("viewSidecarRoute requires a non-empty surface".to_string())
    );
    assert_eq!(
        route(
            json!({"surface": "tab-a", "generation": 0, "sidecar": "probe", "id": "tab-a", "on": true})
        ),
        Err("viewSidecarRoute source generation must be positive".to_string())
    );
    assert_eq!(
        route(
            json!({"surface": "tab-a", "generation": 9_007_199_254_740_992u64, "sidecar": "probe", "id": "tab-a", "on": true})
        ),
        Err(
            "viewSidecarRoute source generation exceeds the JavaScript safe integer limit"
                .to_string()
        )
    );
    assert_eq!(
        route(
            json!({"surface": "tab-a", "generation": 3, "sidecar": "probe", "id": "", "on": true})
        ),
        Err("viewSidecarRoute requires a non-empty id".to_string())
    );
    assert_eq!(
        route(json!({"surface": "tab-a", "generation": 3, "sidecar": "probe", "id": "tab-a"})),
        Err("argument request.on is missing".to_string())
    );
}

// contract: sidecar.route.delivery
#[test]
fn a_message_reaches_the_page_only_while_it_listens_and_each_routed_view() {
    let routes = SidecarRoutes::default();
    let targets = routes.targets("probe", "tab-a");
    assert!(
        !targets.page && targets.views.is_empty(),
        "a pair without a route has no receiver"
    );
    routes.listen("probe", "tab-a", true);
    routes.listen("probe", "tab-a", true);
    routes.route_view("tab-a", 4, "probe", "tab-a", true);
    routes.route_view("tab-a", 4, "probe", "tab-a", true);
    routes.route_view("tab-b", 2, "probe", "tab-a", true);
    let targets = routes.targets("probe", "tab-a");
    assert!(targets.page, "the page listens");
    assert_eq!(
        targets.views,
        vec![("tab-a".to_string(), 4), ("tab-b".to_string(), 2)],
        "a repeated call changes nothing"
    );
    assert!(
        !routes.targets("other", "tab-a").page,
        "a route belongs to its sidecar"
    );
    routes.listen("probe", "tab-a", false);
    routes.route_view("tab-b", 2, "probe", "tab-a", false);
    let targets = routes.targets("probe", "tab-a");
    assert!(!targets.page, "the page stopped listening");
    assert_eq!(targets.views, vec![("tab-a".to_string(), 4)]);
    routes.remove_view("probe", "tab-a", "tab-a", 4);
    assert!(
        routes.targets("probe", "tab-a").views.is_empty(),
        "a route of an ended generation is removed"
    );
    routes.listen("probe", "tab-a", true);
    routes.route_view("tab-a", 5, "probe", "tab-a", true);
    routes.clear();
    let targets = routes.targets("probe", "tab-a");
    assert!(
        !targets.page && targets.views.is_empty(),
        "a load of the main document removes every route"
    );
}

// contract: sidecar.route.delivery
#[test]
fn the_view_message_wraps_the_raw_body_without_parsing_it_again() {
    let body = RawValue::from_string(r#"{"event":"screen","rows":2}"#.to_string()).unwrap();
    let text = view_message("tab-\"a", &[], &body);
    assert_eq!(
        text,
        r#"{"sok":1,"event":"sidecar.message","data":{"id":"tab-\"a","body":{"event":"screen","rows":2}}}"#
    );
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["data"]["body"]["rows"], json!(2));
}

// contract: sidecars.protocol.reply-cids-reach-the-owner
#[test]
fn the_view_message_names_the_identifiers_of_the_requests_that_it_answers() {
    let body = RawValue::from_string(r#"{"ack":true}"#.to_string()).unwrap();
    let text = view_message(
        "tab-1",
        &["b1.7".to_string(), "view-a.1".to_string()],
        &body,
    );
    assert_eq!(
        text,
        r#"{"sok":1,"event":"sidecar.message","data":{"id":"tab-1","cids":["b1.7","view-a.1"],"body":{"ack":true}}}"#
    );
}

// Each view message refuses a generation of 0 with the source generation text of the spec; the Go host gives the same texts.
// contract: host.generation-and-missing-field-texts
#[test]
fn view_messages_refuse_generation_zero_with_the_source_generation_text() {
    use crate::documents::{ViewEventRequest, ViewReply, ViewRequest};
    let request = ViewRequest {
        surface: "tab-a".into(),
        generation: 0,
        id: 1,
        command: "probe".into(),
        params: None,
        caller: serde_json::json!({"kind": "core"}),
        cids: Vec::new(),
    };
    let event = ViewEventRequest {
        surface: "tab-a".into(),
        generation: 0,
        event: "probe".into(),
        data: None,
    };
    let reply = ViewReply {
        page: "main".into(),
        surface: "tab-a".into(),
        generation: 0,
        id: 1,
        result: Some(json!(1)),
        error: None,
    };
    let mut failures = Vec::new();
    let checks = [
        (
            crate::documents::view_request_message(&request),
            "view request source generation must be positive",
        ),
        (
            crate::documents::view_event_message(&event),
            "view event source generation must be positive",
        ),
        (
            crate::documents::view_reply_message(&reply),
            "view reply source generation must be positive",
        ),
    ];
    for (got, want) in checks {
        if got != Err(want.to_string()) {
            failures.push(format!("{got:?}, want {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
