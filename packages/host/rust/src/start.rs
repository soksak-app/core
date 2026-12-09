//! The start document of the main page (docs/spec/native-host.md#page-start). The page fetches this document as a
//! module graph so that it draws its first screen before its first await, and the host starts the page before it
//! answers this request.

use crate::framework::{AppHandle, Manager};
use http::Response;
use serde_json::Value;

use crate::application_log::log_error;

/// The scheme of application documents inside webviews (docs/spec/native-host.md#application-addresses). A custom
/// scheme handler, which knows the requesting webview, answers the start document at soksak://core/start.json.
pub const SCHEME: &str = "soksak";

/// The owner of core documents in sok addresses.
pub const CORE: &str = "core";

/// The path through which the main page fetches the start document.
pub const START_DOCUMENT_PATH: &str = "/start.json";

/// The end of the host of a request whose host names the owner under `localhost`, `soksak://<owner>.localhost/<path>`.
pub const LOCAL_HOST_SUFFIX: &str = ".localhost";

/// The owner and the path of a request whose address names the owner as its host, `soksak://<owner>/<path>`
/// (docs/spec/native-host.md#application-addresses). A request without a host names no owner, so serve answers it not found.
pub fn owner_in_host(address: &http::Uri) -> (String, String) {
    let owner = match address.host() {
        Some(host) => host.to_string(),
        None => String::new(),
    };
    (owner, address.path().to_string())
}

/// The owner and the path of a request whose host names the owner under `localhost`, `soksak://<owner>.localhost/<path>`: the
/// form of the requests of a web view that reaches the scheme at `http://soksak.<owner>.localhost/<path>`
/// (docs/spec/native-host.md#application-addresses). A request whose host does not end with `.localhost` names no owner, so serve
/// answers it not found.
pub fn owner_in_local_host(address: &http::Uri) -> (String, String) {
    let owner = match address
        .host()
        .and_then(|host| host.strip_suffix(LOCAL_HOST_SUFFIX))
    {
        Some(owner) => owner.to_string(),
        None => String::new(),
    };
    (owner, address.path().to_string())
}

/// The error when the requesting webview is not the main webview of any window.
pub const NO_WINDOW: &str = "the start document request names no window";

/// The start document that holds the workspace snapshot, or the error of the snapshot in its place, the window button
/// reply, the surfaces with a pending image detach and the name of the window, which windows.list gives as its window.
pub fn start_document(
    workspace: &Result<Value, String>,
    controls: &Value,
    pending_surfaces: &[String],
    window: &str,
) -> Result<Vec<u8>, String> {
    #[derive(serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Document<'a> {
        #[serde(skip_serializing_if = "Option::is_none")]
        workspace: Option<&'a Value>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<&'a str>,
        controls: &'a Value,
        pending_surfaces: &'a [String],
        window: &'a str,
    }
    let (workspace, error) = match workspace {
        Ok(workspace) => (Some(workspace), None),
        Err(error) => (None, Some(error.as_str())),
    };
    crate::json_write::write_json(&Document {
        workspace,
        error,
        controls,
        pending_surfaces,
        window,
    })
    .map_err(|error| error.to_string())
}

/// The workspace part and the window button reply of a start document. The title bar is set to the first-row height of the
/// common settings of the snapshot before the controls are read (docs/spec/native-surfaces.md#title-bar-height). When the
/// snapshot fails, the title bar takes the height for absent settings and the snapshot error takes the place of the
/// workspace, so the page reserves the window button area before it shows the error (docs/spec/native-host.md#page-start).
pub(crate) fn start_parts(
    snapshot: Result<Value, String>,
    titlebar: impl FnOnce(&Value) -> Result<(), String>,
    controls: impl FnOnce() -> Result<Value, String>,
) -> Result<(Result<Value, String>, Value), String> {
    let workspace = snapshot.and_then(|snapshot| {
        if snapshot.get("common").is_some_and(Value::is_object) {
            Ok(snapshot)
        } else {
            Err("the workspace snapshot has no common settings".to_string())
        }
    });
    let absent = Value::Object(serde_json::Map::new());
    titlebar(
        workspace
            .as_ref()
            .map_or(&absent, |snapshot| &snapshot["common"]),
    )?;
    let controls = controls()?;
    Ok((workspace, controls))
}

/// Runs the page start, which sends the image detaches without waiting for them, then builds the parts of the document,
/// and reads the pending surfaces last, so a detach that ends later is told by its image-detach-ended event.
pub(crate) fn after_page_started(
    window: &str,
    page_started: impl FnOnce() -> Result<(), String>,
    parts: impl FnOnce() -> Result<(Result<Value, String>, Value), String>,
    pending_surfaces: impl FnOnce() -> Result<Vec<String>, String>,
) -> Result<Vec<u8>, String> {
    page_started()?;
    let (workspace, controls) = parts()?;
    let pending = pending_surfaces()?;
    start_document(&workspace, &controls, &pending, window)
}

/// Passes a start document request to start with the label of the requesting webview. Another owner or path is not
/// found. When no window is found, it starts no page and answers 400; another failure answers 500. page_origin is the
/// origin of the main page, which the framework adapter gives: the page fetches documents of other schemes with CORS.
pub fn serve(
    page_origin: &str,
    owner: &str,
    path: &str,
    webview: &str,
    start: impl FnOnce(&str) -> Result<Vec<u8>, String>,
) -> Response<Vec<u8>> {
    let failure = |status: u16, text: String| {
        Response::builder()
            .status(status)
            .header("Content-Type", "text/plain; charset=utf-8")
            .header("Access-Control-Allow-Origin", page_origin)
            .body(format!("{text}\n").into_bytes())
            // default: a response built from a fixed state and fixed headers does not fail, and when it fails, an empty
            // 500 response is used.
            .unwrap_or_else(|_| Response::new(vec![]))
    };
    if owner != CORE || path != START_DOCUMENT_PATH {
        return failure(404, format!("{SCHEME}://{owner}{path} not found"));
    }
    match start(webview) {
        Ok(data) => Response::builder()
            .status(200)
            .header("Content-Type", "application/json")
            .header("Cache-Control", "no-store")
            .header("Access-Control-Allow-Origin", page_origin)
            .body(data)
            // default: a start document whose response could not be built records that error and answers with 500.
            .unwrap_or_else(|error| {
                log_error(START_DOCUMENT_PATH, &error);
                failure(500, error.to_string())
            }),
        Err(error) => {
            log_error(START_DOCUMENT_PATH, &error);
            failure(if error == NO_WINDOW { 400 } else { 500 }, error)
        }
    }
}

/// Answers a start document request as serve does, on a thread of its own: the framework asks for the document on the
/// main thread, and building the document waits for later turns of that thread, so respond receives the response when the
/// document is built (docs/spec/native-host.md#page-start).
pub fn serve_async(
    page_origin: &str,
    owner: String,
    path: String,
    webview: String,
    start: impl FnOnce(&str) -> Result<Vec<u8>, String> + Send + 'static,
    respond: impl FnOnce(Response<Vec<u8>>) + Send + 'static,
) {
    let page_origin = page_origin.to_string();
    crate::routine::spawn_named("start-document", move || {
        respond(serve(&page_origin, &owner, &path, &webview, start));
    });
}

/// Starts the main page of the window whose main webview is webview and builds the start document of that window.
/// Before it answers, it leaves the window not ready, ends the requests sent to the previous page, and cleans up the
/// surface documents, image regions and modals of the previous page.
pub fn start_page(app: &AppHandle, webview: &str) -> Result<Vec<u8>, String> {
    let window = app
        .get_window(webview)
        .filter(|window| window.label() == webview)
        .ok_or_else(|| NO_WINDOW.to_string())?;
    start_waited_page(
        window.label(),
        || crate::windows::window_data(&window),
        // The start document is built off the main thread, and the cleanup of the earlier page calls the native layout,
        // which runs only on the main thread (docs/spec/native-host.md#page-start).
        || {
            let started = window.clone();
            crate::exposure::on_main(&window, move || crate::windows::page_started(&started))
        },
        || {
            let snapshot = crate::windows::start_snapshot(app, window.label());
            // The first draw of the page does not wait for readiness, so the title bar is first set to the height of that first
            // row, and then the controls are read (docs/spec/native-surfaces.md#title-bar-height).
            start_parts(
                snapshot,
                |common| crate::windows::start_titlebar(&window, common, false),
                || {
                    crate::json_write::json_value(crate::windows::window_chrome(&window)?)
                        .map_err(|error| error.to_string())
                },
            )
        },
        || {
            Ok(crate::windows::window_data(&window)?
                .images
                .pending_detach_surfaces())
        },
    )
}

/// Starts the workbench of window as a main page starts: the host leaves the previous workbench of the window. A workbench without a
/// page calls it for each build, in place of the request of the start document, and draws its own title bar row. shown tells that the
/// window shows the last frame of its previous workbench, which it holds until the first screen of the new workbench. A failed step
/// ends the reloads that wait for the workbench and fails the start with its reason, as a start document request fails; a snapshot
/// that fails sets the title bar for absent settings and leaves its error to the workbench, which reads the workspace itself.
pub fn start_workbench(window: &crate::framework::Window, shown: bool) -> Result<(), String> {
    let started = (|| {
        let target = window.clone();
        crate::exposure::on_main(window, move || crate::windows::page_started(&target))?;
        // The start retired the view source events of the previous workbench, and the new workbench receives them as a main page
        // receives them through the stream that it registers at its start.
        crate::windows::register_workbench_view_source_events(window)?;
        // The workbench draws its first row at the height of the common settings (docs/spec/native-surfaces.md#title-bar-height).
        let snapshot = crate::windows::start_snapshot(window.app_handle(), window.label());
        start_parts(
            snapshot,
            |common| crate::windows::start_titlebar(window, common, shown),
            || Ok(Value::Null),
        )
        .map(drop)
    })();
    if let Err(reason) = &started
        && let Ok(data) = crate::windows::window_data(window)
    {
        crate::windows::end_reloads(
            &data,
            Err(crate::windows::ReloadEnd::NotStarted(format!(
                "the reloaded page did not start: {reason}"
            ))),
        );
    }
    started
}

/// Starts a page as `after_page_started` does and ends the reloads that wait for it when it does not start: when a step
/// fails, and when its document carries the error of the snapshot, because such a page shows that error and reports no
/// ready. reloads gives the window data that holds those reloads.
pub(crate) fn start_waited_page(
    window: &str,
    reloads: impl FnOnce() -> Result<std::sync::Arc<crate::windows::WindowData>, String>,
    page_started: impl FnOnce() -> Result<(), String>,
    parts: impl FnOnce() -> Result<(Result<Value, String>, Value), String>,
    pending_surfaces: impl FnOnce() -> Result<Vec<String>, String>,
) -> Result<Vec<u8>, String> {
    let mut snapshot_failure = None;
    let started = after_page_started(
        window,
        page_started,
        || {
            let parts = parts();
            if let Ok((Err(failure), _)) = &parts {
                snapshot_failure = Some(failure.clone());
            }
            parts
        },
        pending_surfaces,
    );
    // A reload that waits for this page ends with the reason that the page did not start.
    if let Some(reason) = started.as_ref().err().cloned().or(snapshot_failure)
        && let Ok(data) = reloads()
    {
        crate::windows::end_reloads(
            &data,
            Err(crate::windows::ReloadEnd::NotStarted(format!(
                "the reloaded page did not start: {reason}"
            ))),
        );
    }
    started
}

#[cfg(test)]
#[path = "start_test.rs"]
mod start_tests;
