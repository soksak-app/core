//! The page origin and the request form of the soksak scheme of the Windows platform of the Tauri adapter
//! (docs/spec/native-host.md#application-addresses).

use super::Windows;
use crate::platform::Platform;

/// The main page `tauri://localhost` has the origin `http://tauri.localhost` in WebView2, which the start document allows.
// contract: native-host.address.windows-page-origin-is-the-http-form
#[test]
fn the_page_origin_is_the_http_form_of_the_tauri_scheme() {
    assert_eq!(Windows.page_origin(), "http://tauri.localhost");
}

/// The page requests a document at `http://soksak.<owner>.localhost/<path>`, which reaches the handler as
/// `soksak://<owner>.localhost/<path>`; an address that names the owner as its host without `localhost` names no document.
// contract: native-host.address.localhost-host-names-the-owner
#[test]
fn a_request_under_localhost_names_the_owner_in_its_host() {
    let address = |text: &str| {
        text.parse::<tauri::http::Uri>()
            .expect("the address parses")
    };
    assert_eq!(
        Windows.scheme_document(&address("soksak://core.localhost/start.json")),
        ("core".to_string(), "/start.json".to_string())
    );
    assert_eq!(
        Windows.scheme_document(&address("soksak://core/start.json")),
        (String::new(), "/start.json".to_string())
    );
}
