//! Checks the start document of the main page (docs/spec/native-host.md#page-start).

use serde_json::json;
use soksak_host::start;

/// The origin of the main page that the fixture adapter gives.
const PAGE_ORIGIN: &str = "fixture://localhost";

// contract: page.start.document
#[test]
fn start_document_carries_the_workspace_and_the_window_controls() {
    let data = start::start_document(
        &Ok(json!({"common": {}, "projects": []})),
        &json!({"controls": {"x": 7.0, "y": 8.0, "w": 52.0, "h": 14.0}, "row": 32.0}),
        &["tab-a".to_string()],
        "main",
    )
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&data).unwrap(),
        json!({"workspace": {"common": {}, "projects": []},
            "controls": {"controls": {"x": 7.0, "y": 8.0, "w": 52.0, "h": 14.0}, "row": 32.0},
            "pendingSurfaces": ["tab-a"], "window": "main"})
    );
    assert!(
        String::from_utf8(data)
            .unwrap()
            .starts_with(r#"{"workspace":"#)
    );
}

// contract: page.start.requires-window
#[test]
fn start_requests_start_the_requesting_main_webview_only() {
    let mut started = vec![];
    let mut start = |webview: &str| {
        started.push(webview.to_string());
        if webview == "gone" {
            Err(start::NO_WINDOW.to_string())
        } else {
            Ok(br#"{"workspace":{},"controls":null}"#.to_vec())
        }
    };
    let response = start::serve(
        PAGE_ORIGIN,
        start::CORE,
        start::START_DOCUMENT_PATH,
        "main",
        &mut start,
    );
    assert_eq!(response.status(), 200);
    assert_eq!(response.body(), br#"{"workspace":{},"controls":null}"#);
    assert_eq!(response.headers()["Content-Type"], "application/json");
    assert_eq!(response.headers()["Cache-Control"], "no-store");
    assert_eq!(
        response.headers()["Access-Control-Allow-Origin"],
        PAGE_ORIGIN
    );
    let response = start::serve(
        PAGE_ORIGIN,
        start::CORE,
        start::START_DOCUMENT_PATH,
        "gone",
        &mut start,
    );
    assert_eq!(response.status(), 400);
    assert_eq!(
        response.body(),
        b"the start document request names no window\n"
    );
    let response = start::serve(PAGE_ORIGIN, start::CORE, "/index.html", "main", &mut start);
    assert_eq!(response.status(), 404);
    assert_eq!(response.body(), b"soksak://core/index.html not found\n");
    assert_eq!(started, vec!["main".to_string(), "gone".to_string()]);
}

// contract: page.start.sok-core-owner
/// Tauri serves the start document at soksak://core/start.json (docs/spec/native-host.md#application-addresses); an
/// address of another owner answers not found without starting a window.
#[test]
fn start_document_is_served_at_the_core_owner_of_soksak() {
    assert_eq!(start::SCHEME, "soksak");
    assert_eq!(start::CORE, "core");
    let mut started = vec![];
    let mut start = |webview: &str| {
        started.push(webview.to_string());
        Ok(b"{}".to_vec())
    };
    let response = start::serve(
        PAGE_ORIGIN,
        "probe",
        start::START_DOCUMENT_PATH,
        "main",
        &mut start,
    );
    assert_eq!(response.status(), 404);
    assert_eq!(response.body(), b"soksak://probe/start.json not found\n");
    assert!(started.is_empty());
}

/// The owner and the path of an address that names the owner as its host, `soksak://<owner>/<path>`
/// (docs/spec/native-host.md#application-addresses).
// contract: native-host.address.owner-host-names-owner-and-path
#[test]
fn an_address_with_the_owner_as_its_host_names_that_owner_and_path() {
    let address = |text: &str| text.parse::<http::Uri>().expect("the address parses");
    assert_eq!(
        start::owner_in_host(&address("soksak://core/start.json")),
        ("core".to_string(), "/start.json".to_string())
    );
    assert_eq!(
        start::owner_in_host(&address("soksak://probe/ui/page.html")),
        ("probe".to_string(), "/ui/page.html".to_string())
    );
}

/// A web view that reaches the scheme at `http://soksak.<owner>.localhost/<path>` asks for `soksak://<owner>.localhost/<path>`,
/// whose host names the owner under `localhost`; a host that does not end with `.localhost` names no owner
/// (docs/spec/native-host.md#application-addresses).
// contract: native-host.address.localhost-host-names-the-owner
#[test]
fn an_address_under_localhost_names_the_owner_in_its_host() {
    let address = |text: &str| text.parse::<http::Uri>().expect("the address parses");
    assert_eq!(
        start::owner_in_local_host(&address("soksak://core.localhost/start.json")),
        ("core".to_string(), "/start.json".to_string())
    );
    assert_eq!(
        start::owner_in_local_host(&address("soksak://probe.localhost/ui/page.html")),
        ("probe".to_string(), "/ui/page.html".to_string())
    );
    assert_eq!(
        start::owner_in_local_host(&address("soksak://core/start.json")),
        (String::new(), "/start.json".to_string())
    );
    assert_eq!(
        start::owner_in_local_host(&address("soksak://localhost/core/start.json")),
        (String::new(), "/core/start.json".to_string())
    );
}

/// The start document request in the form under localhost starts the page and answers the document, as the request that names
/// the owner as its host does (docs/spec/native-host.md#page-start).
// contract: native-host.address.localhost-start-document-starts-its-webview
#[test]
fn a_start_document_request_under_localhost_starts_the_requesting_webview() {
    let (owner, path) = start::owner_in_local_host(
        &"soksak://core.localhost/start.json"
            .parse::<http::Uri>()
            .expect("the address parses"),
    );
    let mut started = vec![];
    let mut start = |webview: &str| {
        started.push(webview.to_string());
        Ok(b"{}".to_vec())
    };
    let response = start::serve(PAGE_ORIGIN, &owner, &path, "main", &mut start);
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["Access-Control-Allow-Origin"],
        PAGE_ORIGIN
    );
    assert_eq!(started, vec!["main".to_string()]);
}
