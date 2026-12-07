//! Tests of the page origin, the request form and the start document of the soksak scheme of the main page of Windows
//! (docs/spec/native-host.md#application-addresses).

use std::sync::mpsc;

/// The page files `app://localhost` have the origin `http://app.localhost` in WebView2, which the start document allows.
#[test]
fn the_page_origin_is_the_http_form_of_the_app_scheme() {
    assert_eq!(super::PAGE_ORIGIN, "http://app.localhost");
}

/// The page requests a document at `http://soksak.<owner>.localhost/<path>`, which reaches the handler as
/// `soksak://<owner>.localhost/<path>`; an address that names the owner as its host without `localhost` names no document.
#[test]
fn a_request_under_localhost_names_the_owner_in_its_host() {
    let address = |text: &str| text.parse::<http::Uri>().expect("the address parses");
    assert_eq!(
        super::scheme_document(&address("soksak://core.localhost/start.json")),
        ("core".to_string(), "/start.json".to_string())
    );
    assert_eq!(
        super::scheme_document(&address("soksak://core/start.json")),
        (String::new(), "/start.json".to_string())
    );
}

// contract: gpuikit.start.answers-the-document-of-its-web-view
#[test]
fn a_start_document_request_is_answered_with_the_document_of_its_web_view() {
    let (sender, receiver) = mpsc::channel();
    let address: http::Uri = "soksak://core.localhost/start.json"
        .parse()
        .expect("the start address parses");
    super::answer_start(
        &address,
        "main".to_string(),
        |webview| Ok(format!("{{\"window\":\"{webview}\"}}").into_bytes()),
        move |response| {
            sender
                .send(response)
                .expect("the test receives the response")
        },
    );
    let response = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the start document is answered");
    assert_eq!(
        response.status(),
        http::StatusCode::OK,
        "body: {}",
        String::from_utf8_lossy(response.body())
    );
    assert_eq!(response.body(), b"{\"window\":\"main\"}");
    assert_eq!(
        response.headers()["Access-Control-Allow-Origin"],
        super::PAGE_ORIGIN,
        "the start document allows the origin that WebView2 gives the page files"
    );
}
