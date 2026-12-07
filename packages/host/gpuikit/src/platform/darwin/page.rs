//! The main page of macOS: the wry web views of a window with the call channel of the page runtime, the soksak scheme of the
//! start documents and the app scheme of the page files of the host. The main web view of each window shows the page workbench
//! until the composition of K2 above the content view of GPUI replaces it (docs/spec/hosts.md#gpuikit-decisions).

use std::sync::Arc;

use soksak_host::assets::Assets;
use soksak_host::framework::{
    self as port, AppHandle, LogicalPosition, LogicalSize, PlatformWebview,
};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtDarwin};

use crate::frontend::{Frontend, record_of_webview};
use crate::platform::{MainPage, View};
use crate::service;

/// The wry web view of a handle of the main page, which `build_webview` boxed.
fn webview(view: View) -> *mut WebView {
    view.cast()
}

/// The origin that serves the page files of the host, as tauriv2 serves its pages from tauri://localhost. The
/// start documents of the soksak scheme answer their CORS header with it.
const PAGE_APP_ORIGIN: &str = "app://localhost";

/// The page assets of the host, which `hold_assets` holds and the app scheme serves.
static PAGE_ASSETS: std::sync::OnceLock<soksak_host::assets::ReportingAssets> =
    std::sync::OnceLock::new();

/// The page assets of the app scheme.
fn page_assets() -> &'static soksak_host::assets::ReportingAssets {
    PAGE_ASSETS
        .get()
        .expect("run holds the page assets before a page loads")
}

/// The reply of a request of the app scheme for path from the page files assets: the bytes of the file with the content
/// type of its extension, or 404. The address of the start file of a directory is the directory with a trailing
/// separator.
fn page_file(assets: &dyn Assets, path: &str) -> http::Response<Vec<u8>> {
    let path = if path == "/" { "/index.html" } else { path };
    let found = assets.get(path);
    // default: a path without a known extension is application/octet-stream, as packages/host/rust/src/installed.rs:423-434 does.
    let content_type = match path.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "jsonl" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    match found {
        Some(bytes) => logged_response(
            path,
            http::Response::builder()
                .status(http::StatusCode::OK)
                .header("Content-Type", content_type)
                .header("Cache-Control", "no-store")
                .body(bytes.into_owned()),
        ),
        None => logged_response(
            path,
            http::Response::builder()
                .status(http::StatusCode::NOT_FOUND)
                .header("Content-Type", "text/plain; charset=utf-8")
                .body(format!("{path} not found\n").into_bytes()),
        ),
    }
}

/// The response that a builder produced. A builder error is logged with the path of the request and answered with 500,
/// as packages/host/tauriv2/src/host.rs:276 logs a failed URL with its error.
fn logged_response(
    path: &str,
    built: Result<http::Response<Vec<u8>>, http::Error>,
) -> http::Response<Vec<u8>> {
    match built {
        Ok(response) => response,
        Err(error) => {
            soksak_host::application_log::log_error(
                "page asset",
                format!("{path}: response: {error}"),
            );
            let mut response = http::Response::new(Vec::new());
            *response.status_mut() = http::StatusCode::INTERNAL_SERVER_ERROR;
            response
        }
    }
}

/// Answers a request of the soksak scheme for address from the web view webview on a thread of its own: start builds the
/// start document of the web view, and respond receives the response.
fn answer_start(
    address: &http::Uri,
    webview: String,
    start: impl FnOnce(&str) -> Result<Vec<u8>, String> + Send + 'static,
    respond: impl FnOnce(http::Response<Vec<u8>>) + Send + 'static,
) {
    soksak_host::start::serve_async(
        PAGE_APP_ORIGIN,
        // default: a request without a host names no owner, so serve answers it not found.
        address.host().unwrap_or_default().to_string(),
        address.path().to_string(),
        webview,
        start,
        respond,
    );
}

/// The message of the page that asks the host to move the window from the press that the page received, which BOOTSTRAP sends.
const WINDOW_DRAG: &str = "soksak:window-drag";

/// The script that runs when each document starts: the call channel of the page runtime over the ipc entry of wry, and the drag of
/// the title bar. The title bar is transparent and the page draws its first row under it, so the web view takes each press there,
/// and AppKit moves the window only on a request: a press of the primary button on an element that the runtime marked with
/// `data-soksak-drag-region` (`draggable`, docs/spec/native-host.md), and not on a child of it such as a tab or a button, sends
/// WINDOW_DRAG, as Tauri does for `data-tauri-drag-region`.
const BOOTSTRAP: &str = r#"
(() => {
  const epoch = `${Date.now()}-${Math.random()}`;
  const pending = new Map();
  const listeners = new Map();
  let stream = null;
  let serial = 0;
  window.__soksak = {
    call(method, args) {
      return new Promise((resolve, reject) => {
        const id = ++serial;
        pending.set(id, { resolve, reject });
        try {
          window.ipc.postMessage(JSON.stringify({ epoch, id, method, args }));
        } catch (error) {
          pending.delete(id);
          reject(error);
        }
      });
    },
    on(name, fn) {
      if (!listeners.has(name)) listeners.set(name, new Set());
      listeners.get(name).add(fn);
      return Promise.resolve(() => listeners.get(name)?.delete(fn));
    },
    event(name, data) {
      // default: no listener is registered for that event, so there is nobody to notify.
      for (const fn of listeners.get(name) ?? []) fn(data);
    },
    onStream(fn) {
      stream = fn;
    },
    stream(text) {
      stream?.(JSON.parse(text));
    },
    receive(message) {
      if (message.event) {
        // default: no listener is registered for that event, so there is nobody to notify.
        for (const fn of listeners.get(message.event) ?? []) fn(message.data);
        return;
      }
      if (message.epoch !== epoch) return;
      const reply = pending.get(message.id);
      if (!reply) return;
      pending.delete(message.id);
      if (message.error) reply.reject(new Error(message.error));
      else reply.resolve(message.result);
    },
  };
  window.addEventListener("mousedown", (event) => {
    // A second press of a double click is no new drag.
    if (event.button !== 0 || event.detail > 1) return;
    const target = event.target;
    if (!(target instanceof Element) || !target.hasAttribute("data-soksak-drag-region")) return;
    window.ipc.postMessage("soksak:window-drag");
  });
})();
"#;

/// The page address at which the main web view of a window loads url, the address of the window relative to the page files.
fn page_address(url: &str) -> String {
    format!("{PAGE_APP_ORIGIN}/{url}")
}

/// The window and web view handles of the port for the web view with label.
pub(super) fn context(app: &AppHandle, label: &str) -> Option<(port::Window, port::Webview)> {
    let (record, _window) = record_of_webview(label)?;
    let frontend: Arc<dyn port::Frontend> = Arc::new(Frontend::new(Arc::clone(&record)));
    let window = app.window_of(Arc::clone(&frontend));
    let webview = app.webview_of(frontend, label.to_string());
    Some((window, webview))
}

/// Runs script in the web view with label. A page that defined no entry drops the delivery; a script that the view refuses is
/// an error record, because the page waits for its delivery.
pub(super) fn deliver(label: &str, script: String) {
    let label = label.to_string();
    // The view is read in the step that runs the script: a close of the view runs on the main thread too, so a view read
    // before the step could be one that a close of an earlier step dropped.
    let delivered = service::on_main(move || {
        let Some((record, _)) = record_of_webview(&label) else {
            return Ok(());
        };
        let Some(view) = record.raw_webview(&label) else {
            return Ok(());
        };
        evaluate(view, &script)
    });
    match delivered {
        Ok(Ok(())) => {}
        Ok(Err(error)) | Err(error) => {
            soksak_host::application_log::log_error("page delivery", error)
        }
    }
}

/// The builder of one web view of the host from base, with the call channel of the runtime over the ipc entry of wry. The web
/// view opens url. The schemes of the host come from `with_schemes`, which the configuration of each web view holds.
pub(super) fn webview_builder<'a>(
    base: WebViewBuilder<'a>,
    app: AppHandle,
    label: &'a str,
    url: String,
    background: Option<port::Color>,
) -> WebViewBuilder<'a> {
    let label_text = label.to_string();
    let ended_app = app.clone();
    let ended_label = label.to_string();
    let mut builder = base
        .with_id(label)
        // WebKit tells the end of the WebContent process of the web view, which leaves the view without a page. The host
        // writes the end and loads the page again, as the tauriv2 host does through the same hook (docs/spec/diagnostics.md).
        .with_on_web_content_process_terminate_handler(move || {
            match context(&ended_app, &ended_label) {
                Some((_window, webview)) => soksak_host::web_content_process_terminated(&webview),
                None => soksak_host::application_log::log_error(
                    "page process",
                    format!("{ended_label}: the ended page process has no web view record"),
                ),
            }
        })
        .with_initialization_script(BOOTSTRAP)
        .with_ipc_handler(move |request| {
            if request.body() == WINDOW_DRAG {
                super::start_window_drag(&label_text);
                return;
            }
            super::bindings::route(&app, &label_text, request.body().to_string());
        })
        .with_url(url);
    if let Some(port::Color(red, green, blue, alpha)) = background {
        builder = builder.with_background_color((red, green, blue, alpha));
    }
    builder
}

/// Adds the soksak scheme of the start documents and the app scheme of the page files to builder.
pub(super) fn with_schemes(builder: WebViewBuilder<'_>, app: AppHandle) -> WebViewBuilder<'_> {
    builder
        .with_asynchronous_custom_protocol("soksak".into(), move |id, request, responder| {
            let app = app.clone();
            answer_start(
                request.uri(),
                id.to_string(),
                move |webview| soksak_host::start::start_page(&app, webview),
                move |response| {
                    // default: a responder of an ended task drops its response, which wry reports to WebKit.
                    responder.respond(response);
                },
            );
        })
        .with_asynchronous_custom_protocol("app".into(), move |_id, request, responder| {
            let path = request.uri().path().to_string();
            // WebKit asks the scheme task on the main thread, so the file is read and answered on a
            // thread of its own, as the start document is (docs/spec/hosts.md#mygo-host).
            soksak_host::routine::spawn_named("page-file", move || {
                responder.respond(page_file(page_assets(), &path));
            });
        })
}

// The operations of a wry web view. The handle is a web view of a record, which lives until close_webview drops it, and each
// operation runs on the main thread.

/// Runs script in the web view.
fn evaluate(view: View, script: &str) -> Result<(), String> {
    unsafe { (*webview(view)).evaluate_script(script) }.map_err(|error| format!("script: {error}"))
}

/// Sets the background colour of a web view that is already open, the same colour that a new web view takes at its creation.
fn set_webview_background(view: View, background: port::Color) -> Result<(), String> {
    let port::Color(red, green, blue, alpha) = background;
    unsafe { (*webview(view)).set_background_color((red, green, blue, alpha)) }
        .map_err(|error| format!("background: {error}"))
}

fn navigate_webview(view: View, url: &str) -> Result<(), String> {
    unsafe { (*webview(view)).load_url(url) }.map_err(|error| format!("navigate {url}: {error}"))
}

fn webview_url(view: View) -> Result<url::Url, String> {
    let address =
        unsafe { (*webview(view)).url() }.map_err(|error| format!("webview url: {error}"))?;
    url::Url::parse(&address).map_err(|error| format!("webview url: {error}"))
}

fn reload_webview(view: View) -> Result<(), String> {
    unsafe { (*webview(view)).reload() }.map_err(|error| format!("reload: {error}"))
}

fn set_webview_visible(view: View, visible: bool) -> Result<(), String> {
    unsafe { (*webview(view)).set_visible(visible) }.map_err(|error| format!("visibility: {error}"))
}

fn focus_webview(view: View) -> Result<(), String> {
    unsafe { (*webview(view)).focus() }.map_err(|error| format!("focus: {error}"))
}

/// The main page of macOS.
pub(super) struct Page;

impl MainPage for Page {
    fn hold_assets(&self, assets: soksak_host::assets::ReportingAssets) {
        // A second application of the process keeps the assets of the first, which serve the same staged page.
        PAGE_ASSETS.get_or_init(|| assets);
    }

    fn main_webview(
        &self,
        window: &gpui_kit::Window,
        app: AppHandle,
        label: &str,
        url: &str,
        background: Option<port::Color>,
    ) -> Result<View, String> {
        super::main_webview(window, app, label, page_address(url), background)
            .map(|view| view.cast())
    }

    fn add_child(
        &self,
        main: View,
        label: String,
        url: url::Url,
        background: Option<port::Color>,
        focused: bool,
        position: LogicalPosition,
        size: LogicalSize,
    ) -> Result<View, String> {
        super::add_child(
            webview(main),
            label,
            url,
            background,
            focused,
            position,
            size,
        )
        .map(|view| view.cast())
    }

    fn close_webview(&self, view: View) {
        // SAFETY: view is a web view that build_webview boxed, and its caller gives it up here.
        drop(unsafe { Box::from_raw(webview(view)) });
    }

    fn platform_webview(&self, view: View) -> Result<PlatformWebview, String> {
        Ok(super::platform_webview(webview(view)))
    }

    fn set_webview_auto_resize(&self, view: View, auto_resize: bool) -> Result<(), String> {
        super::set_webview_auto_resize(webview(view), auto_resize);
        Ok(())
    }

    fn evaluate(&self, view: View, script: &str) -> Result<(), String> {
        evaluate(view, script)
    }

    fn set_background(&self, view: View, background: port::Color) -> Result<(), String> {
        set_webview_background(view, background)
    }

    fn navigate(&self, view: View, url: &str) -> Result<(), String> {
        navigate_webview(view, url)
    }

    fn url(&self, view: View) -> Result<url::Url, String> {
        webview_url(view)
    }

    fn reload(&self, view: View) -> Result<(), String> {
        reload_webview(view)
    }

    fn set_visible(&self, view: View, visible: bool) -> Result<(), String> {
        set_webview_visible(view, visible)
    }

    fn focus(&self, view: View) -> Result<(), String> {
        focus_webview(view)
    }
}

#[cfg(test)]
#[path = "../../../tests/platform/darwin/page_test.rs"]
mod page_test;
