//! Tests of the page files and the start document that the app and soksak schemes of the main page of macOS serve, and of the
//! address of the main web view of a window.

use std::sync::{Arc, OnceLock, mpsc};

/// A folder with the staged index document of a page.
fn staged_folder() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a temporary folder is created");
    std::fs::write(folder.path().join("index.html"), b"<!doctype html>")
        .expect("the index document is written");
    folder
}

// contract: gpuikit.page-files.reads-the-staged-frontend
#[test]
fn the_root_address_serves_the_index_document() {
    let folder = staged_folder();
    let frontend = crate::StagedFrontend::new(folder.path().to_path_buf());
    let response = super::page_file(&frontend, "/");
    assert_eq!(
        response.status(),
        http::StatusCode::OK,
        "body: {}",
        String::from_utf8_lossy(response.body())
    );
    assert_eq!(response.body(), b"<!doctype html>");
}

// contract: gpuikit.page-files.reads-the-staged-frontend
#[test]
fn the_installed_plugin_list_is_served_at_its_page_path() {
    let folder = staged_folder();
    let configuration = tempfile::tempdir().expect("a temporary configuration folder is created");
    let installed_directory = Arc::new(OnceLock::new());
    installed_directory.get_or_init(|| configuration.path().to_path_buf());
    let assets = soksak_host::page_assets(
        Arc::new(crate::StagedFrontend::new(folder.path().to_path_buf())),
        installed_directory,
    );
    let response = super::page_file(&assets, "/installed-plugins.json");
    assert_eq!(
        response.status(),
        http::StatusCode::OK,
        "body: {}",
        String::from_utf8_lossy(response.body())
    );
}

// contract: gpuikit.start.answers-the-document-of-its-web-view
#[test]
fn a_start_document_request_is_answered_with_the_document_of_its_web_view() {
    let (sender, receiver) = mpsc::channel();
    let address: http::Uri = "soksak://core/start.json"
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
        200,
        "body: {}",
        String::from_utf8_lossy(response.body())
    );
    assert_eq!(response.body(), b"{\"window\":\"main\"}");
}

// The library opens a project in a separate window at the address index.html?project=<id>, and the page of that window reads
// the project from its address (docs/spec/projects.md#project-opening).
// contract: gpuikit.framework.main-web-view-loads-the-window-address
#[test]
fn the_main_web_view_loads_the_address_of_the_window() {
    assert_eq!(super::page_address(""), "app://localhost/");
    assert_eq!(
        super::page_address("index.html"),
        "app://localhost/index.html"
    );
    assert_eq!(
        super::page_address("index.html?project=p"),
        "app://localhost/index.html?project=p"
    );
}

// contract: gpuikit.page-files.failed-response-is-500
#[test]
fn a_response_builder_error_is_answered_with_500() {
    let built = http::Response::builder()
        .header("bad\nname", "value")
        .body(Vec::new());
    assert!(
        built.is_err(),
        "a header name with a line break must fail the builder"
    );
    let response = super::logged_response("/index.html", built);
    assert_eq!(response.status(), http::StatusCode::INTERNAL_SERVER_ERROR);
}
