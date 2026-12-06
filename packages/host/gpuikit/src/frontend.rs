//! A GPUI window as the Frontend port of the language host library: its native window and its wry web views.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

use soksak_host::framework::{
    self as port, AppHandle, LogicalPosition, LogicalSize, PlatformWebview, PresentationDone,
    WebviewBuilder, WebviewUrl, WindowEvent,
};
use wry::{WebView, WebViewBuilder};

use crate::platform::current as platform;
use crate::service;

/// A wry web view of a window. The record reaches the view only on the main thread; the pointer lives until
/// `close_webview` drops the view.
struct Webview(*mut WebView);

unsafe impl Send for Webview {}
unsafe impl Sync for Webview {}

/// The closing hook of a window.
type Closing = Box<dyn Fn() -> bool + Send + Sync>;

/// Locks a mutex of a window record. A poisoned lock means that a thread panicked while it held the lock; the panic
/// was reported where it happened. The poison is logged here with the name of the lock, and the guard of the value is
/// returned, because the sections that hold these locks only store or read a value, so the value stays valid.
pub(crate) fn locked<'a, T>(mutex: &'a Mutex<T>, name: &str) -> MutexGuard<'a, T> {
    // default: a poisoned lock keeps the value that its sections stored, which the window records keep valid; the poison is logged here.
    mutex.lock().unwrap_or_else(|error| {
        soksak_host::application_log::log_error(
            "frontend",
            format!("lock {name} is poisoned; continuing with its value"),
        );
        error.into_inner()
    })
}

/// Read-locks a table of the GPUI host, with the poison rule of `locked`.
pub(crate) fn read_locked<'a, T>(table: &'a RwLock<T>, name: &str) -> RwLockReadGuard<'a, T> {
    // default: a poisoned lock keeps the value that its sections stored, which the window records keep valid; the poison is logged here.
    table.read().unwrap_or_else(|error| {
        soksak_host::application_log::log_error(
            "frontend",
            format!("lock {name} is poisoned; continuing with its value"),
        );
        error.into_inner()
    })
}

/// Write-locks a table of the GPUI host, with the poison rule of `locked`.
pub(crate) fn write_locked<'a, T>(table: &'a RwLock<T>, name: &str) -> RwLockWriteGuard<'a, T> {
    // default: a poisoned lock keeps the value that its sections stored, which the window records keep valid; the poison is logged here.
    table.write().unwrap_or_else(|error| {
        soksak_host::application_log::log_error(
            "frontend",
            format!("lock {name} is poisoned; continuing with its value"),
        );
        error.into_inner()
    })
}

/// One window of the GPUI host: its GPUI handle, its native window and its web views by label, the main web view
/// under the label of the window. The record changes its fields only on the main thread.
pub(crate) struct Record {
    label: String,
    /// The native window of the GPUI window, which open_window fills when the window exists.
    window: Mutex<*mut c_void>,
    /// The window of the main web view, which the host library reads as the window: the native window of the GPUI window on
    /// macOS, and on Linux the GtkWindow that holds the main web view (docs/spec/hosts.md#linux-state). open_window fills it.
    host_window: Mutex<*mut c_void>,
    webviews: Mutex<HashMap<String, Webview>>,
    closing: Mutex<Option<Closing>>,
    /// The GPUI window of the record with its root view, which open_window fills.
    root: Mutex<Option<gpui_kit::WindowHandle<crate::Shell>>>,
    /// Whether the host showed the window, after which the workbench of a window without a main page starts.
    shown: std::sync::atomic::AtomicBool,
    /// The frame counters of the window, which the root of a window without a main page reports each frame to.
    frames: Arc<soksak_host::window_frames::WindowFrames>,
}

unsafe impl Send for Record {}
unsafe impl Sync for Record {}

impl Record {
    pub(crate) fn new(label: String) -> Self {
        Self {
            window: Mutex::new(std::ptr::null_mut()),
            host_window: Mutex::new(std::ptr::null_mut()),
            webviews: Mutex::new(HashMap::new()),
            closing: Mutex::new(None),
            frames: Arc::new(soksak_host::window_frames::WindowFrames::new(label.clone())),
            root: Mutex::new(None),
            shown: std::sync::atomic::AtomicBool::new(false),
            label,
        }
    }

    /// The label of the window.
    pub(crate) fn label(&self) -> &str {
        &self.label
    }

    /// The GPUI window of the record with its root view, which open_window filled.
    pub(crate) fn root(&self) -> Option<gpui_kit::WindowHandle<crate::Shell>> {
        *locked(&self.root, "root")
    }

    /// The frame counters of the window.
    pub(crate) fn frames(&self) -> Arc<soksak_host::window_frames::WindowFrames> {
        Arc::clone(&self.frames)
    }

    /// Fills the GPUI window of the record.
    pub(crate) fn set_root(&self, root: gpui_kit::WindowHandle<crate::Shell>) {
        *locked(&self.root, "root") = Some(root);
    }

    /// The native window of the record, which open_window filled.
    pub(crate) fn window_handle(&self) -> *mut c_void {
        *locked(&self.window, "window")
    }

    /// Fills the native window of the record.
    pub(crate) fn set_window(&self, window: *mut c_void) {
        *locked(&self.window, "window") = window;
    }

    /// The window of the main web view that the host library reads, which open_window filled.
    pub(crate) fn host_window(&self) -> *mut c_void {
        *locked(&self.host_window, "host window")
    }

    /// Fills the window of the main web view that the host library reads.
    pub(crate) fn set_host_window(&self, window: *mut c_void) {
        *locked(&self.host_window, "host window") = window;
    }

    /// Stores the closing hook of the window.
    pub(crate) fn set_closing(&self, hook: Closing) {
        *locked(&self.closing, "closing") = Some(hook);
    }

    /// Runs the closing hook of the window; no hook keeps the window open to close it.
    pub(crate) fn closing_kept(&self) -> bool {
        locked(&self.closing, "closing")
            .as_ref()
            .map(|hook| hook())
            // default: with no closing hook no close is prevented, as packages/host/tauriv2/src/frontend.rs:195-203 does, so the window closes.
            .unwrap_or(false)
    }

    /// The labels of the web views of the window.
    pub(crate) fn webview_labels(&self) -> Vec<String> {
        locked(&self.webviews, "webviews").keys().cloned().collect()
    }

    /// The native web view with label, or an error when no such web view is open.
    pub(crate) fn webview(&self, label: &str) -> port::Result<*mut WebView> {
        locked(&self.webviews, "webviews")
            .get(label)
            .map(|view| view.0)
            .ok_or_else(|| port::Error::from(format!("webview {label} is not open")))
    }

    /// The raw main web view of the window, for the platform layer.
    pub(crate) fn raw_webview(&self, label: &str) -> Option<*mut WebView> {
        locked(&self.webviews, "webviews")
            .get(label)
            .map(|view| view.0)
    }

    /// Adds the web view with label to the record.
    pub(crate) fn add_webview(&self, label: String, view: *mut WebView) {
        locked(&self.webviews, "webviews").insert(label, Webview(view));
    }

    /// Takes every web view of the record, whose window ends.
    pub(crate) fn take_webviews(&self) -> Vec<*mut WebView> {
        locked(&self.webviews, "webviews")
            .drain()
            .map(|(_, view)| view.0)
            .collect()
    }

    /// Removes the web view with label from the record.
    pub(crate) fn remove_webview(&self, label: &str) {
        locked(&self.webviews, "webviews").remove(label);
    }
}

/// The windows of the GPUI host by label.
pub(crate) fn windows() -> &'static RwLock<HashMap<String, Arc<Record>>> {
    static WINDOWS: OnceLock<RwLock<HashMap<String, Arc<Record>>>> = OnceLock::new();
    WINDOWS.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Registers the record of the window with label.
pub(crate) fn register(_label: String, record: Arc<Record>) {
    write_locked(windows(), "windows").insert(_label, record);
}

/// The labels of the open windows.
pub(crate) fn labels() -> Vec<String> {
    read_locked(windows(), "windows").keys().cloned().collect()
}

/// The record of the window with label.
pub(crate) fn record(label: &str) -> Option<Arc<Record>> {
    read_locked(windows(), "windows").get(label).cloned()
}

/// The record of the window that holds the web view with label, and the window label.
pub(crate) fn record_of_webview(label: &str) -> Option<(Arc<Record>, String)> {
    let all = read_locked(windows(), "windows");
    for (window, record) in all.iter() {
        if locked(&record.webviews, "webviews").contains_key(label) {
            return Some((Arc::clone(record), window.clone()));
        }
    }
    None
}

/// The window and web view handles of the port for the web view with label.
pub(crate) fn context(app: &AppHandle, label: &str) -> Option<(port::Window, port::Webview)> {
    let (record, _window) = record_of_webview(label)?;
    let frontend: Arc<dyn port::Frontend> = Arc::new(Frontend::new(Arc::clone(&record)));
    let window = app.window_of(Arc::clone(&frontend));
    let webview = app.webview_of(frontend, label.to_string());
    Some((window, webview))
}

/// Runs script in the web view with label. A page that defined no entry drops the delivery; a script that the view refuses is
/// an error record, because the page waits for its delivery.
pub(crate) fn deliver(label: &str, script: String) {
    let Some((record, _)) = record_of_webview(label) else {
        return;
    };
    let Some(view) = record.raw_webview(label) else {
        return;
    };
    let view = view as usize;
    match service::on_main(move || evaluate(view as *mut WebView, &script)) {
        Ok(Ok(())) => {}
        Ok(Err(error)) | Err(error) => {
            soksak_host::application_log::log_error("page delivery", error)
        }
    }
}

/// The builder of one web view of the host from base, with the call channel of the runtime, which wry offers on every system.
/// The web view opens url. The schemes of the host come from `with_schemes`, which a platform applies once for each place
/// that holds the scheme handlers: the configuration of a web view on macOS, the web context of the process on Linux.
pub(crate) fn webview_builder<'a>(
    base: WebViewBuilder<'a>,
    app: AppHandle,
    label: &'a str,
    url: String,
    background: Option<port::Color>,
) -> WebViewBuilder<'a> {
    let label_text = label.to_string();
    let mut builder = base
        .with_id(label)
        .with_initialization_script(crate::BOOTSTRAP)
        .with_ipc_handler(move |request| {
            crate::bindings::route(&app, &label_text, request.body().to_string());
        })
        .with_url(url);
    if let Some(port::Color(red, green, blue, alpha)) = background {
        builder = builder.with_background_color((red, green, blue, alpha));
    }
    builder
}

/// Adds the soksak scheme of the start documents and the app scheme of the page files to builder.
pub(crate) fn with_schemes(builder: WebViewBuilder<'_>, app: AppHandle) -> WebViewBuilder<'_> {
    builder
        .with_asynchronous_custom_protocol("soksak".into(), move |id, request, responder| {
            let app = app.clone();
            crate::answer_start(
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
                responder.respond(crate::page_file(crate::page_assets(), &path));
            });
        })
}

// The operations of a wry web view that wry offers on every system. The pointer is a web view of a record, which lives until
// close_webview drops it, and each operation runs on the main thread.

/// Runs script in the web view.
fn evaluate(view: *mut WebView, script: &str) -> Result<(), String> {
    unsafe { (*view).evaluate_script(script) }.map_err(|error| format!("script: {error}"))
}

/// Sets the background colour of a web view that is already open, the same colour that a new web view takes at its creation.
fn set_webview_background(view: *mut WebView, background: port::Color) -> Result<(), String> {
    let port::Color(red, green, blue, alpha) = background;
    unsafe { (*view).set_background_color((red, green, blue, alpha)) }
        .map_err(|error| format!("background: {error}"))
}

fn navigate_webview(view: *mut WebView, url: &str) -> Result<(), String> {
    unsafe { (*view).load_url(url) }.map_err(|error| format!("navigate {url}: {error}"))
}

fn webview_url(view: *mut WebView) -> Result<url::Url, String> {
    let address = unsafe { (*view).url() }.map_err(|error| format!("webview url: {error}"))?;
    url::Url::parse(&address).map_err(|error| format!("webview url: {error}"))
}

fn reload_webview(view: *mut WebView) -> Result<(), String> {
    unsafe { (*view).reload() }.map_err(|error| format!("reload: {error}"))
}

fn set_webview_visible(view: *mut WebView, visible: bool) -> Result<(), String> {
    unsafe { (*view).set_visible(visible) }.map_err(|error| format!("visibility: {error}"))
}

fn focus_webview(view: *mut WebView) -> Result<(), String> {
    unsafe { (*view).focus() }.map_err(|error| format!("focus: {error}"))
}

/// Runs the work with the native web view with label on the main thread and returns its answer.
fn with_webview_value<T: Send + 'static>(
    record: &Record,
    label: &str,
    work: impl FnOnce(*mut WebView) -> Result<T, String> + Send + 'static,
) -> port::Result<T> {
    let view = record.webview(label)? as usize;
    service::on_main(move || work(view as *mut WebView))
        .map_err(port::Error::from)?
        .map_err(port::Error::from)
}

/// The script that delivers an event with name and payload to the entry of the page runtime.
fn event_script(name: &str, payload: &serde_json::Value) -> port::Result<String> {
    Ok(format!(
        "window.__soksak && window.__soksak.event({}, {})",
        serde_json::to_string(name).map_err(|error| port::Error::from(error.to_string()))?,
        payload
    ))
}

/// A GPUI window of the framework.
pub struct Frontend {
    record: Arc<Record>,
}

impl Frontend {
    pub(crate) fn new(record: Arc<Record>) -> Self {
        Self { record }
    }
}

impl port::Frontend for Frontend {
    fn name(&self) -> &str {
        &self.record.label
    }

    fn title(&self) -> port::Result<String> {
        self.with_window(|window| platform().title(window))
    }

    fn set_title(&self, title: &str) -> port::Result<()> {
        let title = title.to_string();
        self.with_window(move |window| platform().set_title(window, &title))
    }

    fn set_background(&self, background: Option<port::Color>) -> port::Result<()> {
        let Some(background) = background else {
            return Ok(());
        };
        let view = self.record.raw_webview(&self.record.label).ok_or_else(|| {
            port::Error::from(format!("webview {} is not open", self.record.label))
        })? as usize;
        service::on_main(move || set_webview_background(view as *mut WebView, background))
            .map_err(port::Error::from)?
            .map_err(port::Error::from)
    }

    /// Shows the window. The host shows a window after it holds the window, so the first show starts the workbench of a window
    /// without a main page.
    fn show(&self) -> port::Result<()> {
        let window = self.record.host_window() as usize;
        service::on_main(move || {
            // The show of the library applies the rule of the front application (docs/spec/hosts.md#launch-activation).
            if let Err(error) =
                soksak_host::platform::current().and_then(|system| system.show_window(window))
            {
                soksak_host::application_log::log_error("window show", error);
            }
        })
        .map_err(port::Error::from)?;
        let first = !self
            .record
            .shown
            .swap(true, std::sync::atomic::Ordering::SeqCst);
        if first && !platform().main_page() {
            // The window shows no frame of an earlier workbench.
            start_held(Arc::clone(&self.record), false);
        }
        Ok(())
    }

    fn focus(&self) -> port::Result<()> {
        self.with_window(|window| platform().focus_window(window))
    }

    fn is_focused(&self) -> port::Result<bool> {
        self.with_window(|window| platform().is_focused(window))
    }

    fn close(&self) -> port::Result<()> {
        self.with_window(|window| platform().close_window(window))
    }

    fn scale_factor(&self) -> port::Result<f64> {
        self.with_window(|window| platform().scale_factor(window))
    }

    fn size(&self) -> port::Result<LogicalSize> {
        self.with_window(|window| platform().size(window))
    }

    /// The position is the top left of the window in screen coordinates whose origin is the top left of the main
    /// display, as the port states it.
    fn position(&self) -> port::Result<LogicalPosition> {
        self.with_window(|window| platform().position(window))
    }

    fn set_size(&self, size: LogicalSize) -> port::Result<()> {
        self.with_window(move |window| platform().set_size(window, size))
    }

    fn set_position(&self, position: LogicalPosition) -> port::Result<()> {
        self.with_window(move |window| platform().set_position(window, position))
    }

    fn maximize(&self) -> port::Result<()> {
        self.with_window(|window| platform().maximize(window))
    }

    fn unmaximize(&self) -> port::Result<()> {
        self.with_window(|window| platform().unmaximize(window))
    }

    fn is_maximized(&self) -> port::Result<bool> {
        self.with_window(|window| platform().is_maximized(window))
    }

    fn is_fullscreen(&self) -> port::Result<bool> {
        self.with_window(|window| platform().is_fullscreen(window))
    }

    fn is_minimized(&self) -> port::Result<bool> {
        self.with_window(|window| platform().is_minimized(window))
    }

    fn native_window(&self) -> port::Result<*mut c_void> {
        Ok(self.record.host_window())
    }

    fn webviews(&self) -> Vec<String> {
        self.record.webview_labels()
    }

    /// Each page listens with the entry of its own web view. A window without a main page delivers the event to its workbench, and
    /// the reload request of a main page starts its workbench again, because a workbench without a page has nothing to read again.
    fn emit(&self, name: &str, payload: serde_json::Value) -> port::Result<()> {
        if !platform().main_page() {
            if name == "page-reload" {
                return self.start_workbench();
            }
            let name = name.to_string();
            return with_workbench(
                Arc::clone(&self.record),
                "workbench event",
                move |workbench, window, gpui_window, cx| {
                    workbench.emit(window, &name, payload, gpui_window, cx)
                },
            );
        }
        let label = self.record.label.clone();
        let script = event_script(name, &payload)?;
        with_webview_value(&self.record, &label, move |view| evaluate(view, &script))
    }

    fn emit_webviews(&self, name: &str, payload: serde_json::Value) -> port::Result<()> {
        let script = event_script(name, &payload)?;
        for label in self.record.webview_labels() {
            with_webview_value(&self.record, &label, {
                let script = script.clone();
                move |view| evaluate(view, &script)
            })?;
        }
        Ok(())
    }

    fn on_window_event(&self, listener: Box<dyn Fn(&WindowEvent) + Send + Sync>) {
        if let Err(error) =
            self.with_window(move |window| platform().observe_window(window, listener))
        {
            soksak_host::application_log::log_error("frontend", format!("window events: {error}"));
        }
    }

    /// The closing hook runs when the window is asked to close; the should-close registration of open_window
    /// reads it on the main thread.
    fn on_closing(&self, hook: Box<dyn Fn() -> bool + Send + Sync>) {
        self.record.set_closing(hook);
    }

    /// The presentation notice of the main page, or of the workbench of a window without a main page, which answers after a frame
    /// that the window draws after the call presented.
    fn after_presentation(&self, done: PresentationDone) -> port::Result<()> {
        if !platform().main_page() {
            return after_frame(&self.record, done);
        }
        let view = self.record.webview(&self.record.label)? as usize;
        let answered = service::on_main(move || {
            let view = platform().platform_webview(view as *mut WebView)?;
            soksak_host::platform::current()?
                .after_presentation(&view, Box::new(move || done(Ok(()))))
        })
        .map_err(port::Error::from)?;
        answered.map_err(port::Error::from)
    }

    /// The input notice. A main page handled a pointer input when the receipt of the platform answered; the workbench of a window
    /// without a main page reads it in the next frame that it builds, so done runs after a frame that the window draws after the
    /// call presented (docs/spec/exposure.md#methods).
    fn after_input(&self, done: PresentationDone) -> port::Result<()> {
        if !platform().main_page() {
            return after_frame(&self.record, done);
        }
        done(Ok(()));
        Ok(())
    }

    /// The drawing notice of the main page: the rendering update of the page that shows the drawing of ticket presented.
    /// The workbench of a window without a main page draws the preparation of the open transaction in the next frame of the window,
    /// so the presentation notice of that frame is the presentation of the drawing of ticket.
    fn after_drawn(&self, ticket: u64, done: PresentationDone) -> port::Result<()> {
        if !platform().main_page() {
            return after_frame(&self.record, done);
        }
        let window = self.record.host_window() as usize;
        let answered = service::on_main(move || {
            soksak_host::platform::current()?.after_drawn(
                window as soksak_host::platform::Handle,
                ticket,
                done,
            )
        })
        .map_err(port::Error::from)?;
        answered.map_err(port::Error::from)
    }

    /// The settled presentation of the main page: the block of its main web view. A window without a main page presents a frame
    /// that it draws after the settled wait asked for it.
    fn settled_presentation(&self) -> port::Result<*mut c_void> {
        if !platform().main_page() {
            let record = Arc::clone(&self.record);
            let present: soksak_host::platform::Present = Box::new(move |presented| {
                let record = Arc::clone(&record);
                service::post_here(Box::new(move |cx: &mut gpui_kit::App| {
                    after_frame_here(&record, presented, cx)
                }))
            });
            return soksak_host::platform::current()
                .and_then(|system| system.function_presentation(present))
                .map(|block| block as *mut c_void)
                .map_err(port::Error::from);
        }
        let view = self.record.webview(&self.record.label)? as usize;
        let answered = service::on_main(move || {
            let view = platform().platform_webview(view as *mut WebView)?;
            soksak_host::platform::current()?.main_presentation(&view)
        })
        .map_err(port::Error::from)?;
        answered
            .map(|block| block as *mut c_void)
            .map_err(port::Error::from)
    }

    /// Reloads the main page. A window without a main page ends its workbench and builds it again, and a window that the host
    /// showed starts the new workbench at once, while it shows the last frame of the previous one.
    fn start_workbench(&self) -> port::Result<()> {
        if platform().main_page() {
            return self.reload(&self.record.label);
        }
        let record = Arc::clone(&self.record);
        service::post(Box::new(move |cx: &mut gpui_kit::App| {
            let app = crate::app();
            let ended = match (crate::workbench::current(), record.root()) {
                (Ok(workbench), Some(handle)) => {
                    let window = app.window_of(Arc::new(Frontend::new(Arc::clone(&record))));
                    handle
                        .update(cx, |_, gpui_window, cx| {
                            workbench.close(&window, gpui_window, cx)
                        })
                        .map_err(|_| {
                            "the window ended before its workbench started again".to_string()
                        })
                }
                (Err(error), _) => Err(error),
                (_, None) => Err(format!("window {} has no root", record.label)),
            };
            let built = ended.and_then(|()| {
                crate::framework::build_workbench(&app, &record, cx)
                    .map_err(|error| error.to_string())
            });
            match built {
                Ok(()) if record.shown.load(std::sync::atomic::Ordering::SeqCst) => {
                    start_held(record, true)
                }
                Ok(()) => {}
                Err(error) => soksak_host::application_log::log_error("workbench start", error),
            }
        }))
        .map_err(port::Error::from)
    }

    /// Runs script in the main page, or delivers it to the workbench of a window without a main page.
    fn call_workbench(&self, script: &str) -> port::Result<()> {
        if !platform().main_page() {
            let script = script.to_string();
            return with_workbench(
                Arc::clone(&self.record),
                "workbench call",
                move |workbench, window, gpui_window, cx| {
                    workbench.call(window, &script, gpui_window, cx)
                },
            );
        }
        self.eval(&self.record.label, script)
    }

    /// The frames of the workbench of a window without a main page; a main page draws the workbench, and WebKit draws its frames,
    /// so the host counts none.
    fn frames(&self) -> Option<Arc<soksak_host::window_frames::WindowFrames>> {
        (!platform().main_page()).then(|| self.record.frames())
    }

    fn add_child(
        &self,
        builder: WebviewBuilder,
        position: LogicalPosition,
        size: LogicalSize,
    ) -> port::Result<String> {
        let main = self.record.webview(&self.record.label)? as usize;
        let WebviewUrl::External(url) = builder.url;
        let label = builder.label;
        let background = builder.background_color;
        let focused = builder.focused;
        let record = Arc::clone(&self.record);
        let added = label.clone();
        let added_view = service::on_main(move || {
            let view = platform().add_child(
                main as *mut WebView,
                label.clone(),
                url,
                background,
                focused,
                position,
                size,
            );
            (view.map(|view| view as usize), label)
        })
        .map_err(port::Error::from)?;
        let (view, label) = added_view;
        let view = view.map_err(|error| {
            soksak_host::application_log::log_error("add child webview", error.clone());
            port::Error::from("the child web view could not be created")
        })? as *mut WebView;
        record.add_webview(added, view);
        Ok(label)
    }

    fn with_webview(
        &self,
        webview: &str,
        work: Box<dyn FnOnce(PlatformWebview) + Send>,
    ) -> port::Result<()> {
        let view = self.record.webview(webview)? as usize;
        service::on_main(move || platform().platform_webview(view as *mut WebView).map(work))
            .map_err(port::Error::from)?
            .map_err(port::Error::from)
    }

    fn reload(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, reload_webview)
    }

    fn eval(&self, webview: &str, script: &str) -> port::Result<()> {
        let script = script.to_string();
        with_webview_value(&self.record, webview, move |view| evaluate(view, &script))
    }

    fn navigate(&self, webview: &str, url: url::Url) -> port::Result<()> {
        let url = url.to_string();
        with_webview_value(&self.record, webview, move |view| {
            navigate_webview(view, &url)
        })
    }

    fn url(&self, webview: &str) -> port::Result<url::Url> {
        with_webview_value(&self.record, webview, webview_url)
    }

    fn close_webview(&self, webview: &str) -> port::Result<()> {
        let view = self.record.webview(webview)? as usize;
        let removed = webview.to_string();
        service::on_main(move || {
            self_record_remove(&removed);
            platform().close_webview(view as *mut WebView);
        })
        .map_err(port::Error::from)
    }

    fn show_webview(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, |view| {
            set_webview_visible(view, true)
        })
    }

    fn hide_webview(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, |view| {
            set_webview_visible(view, false)
        })
    }

    fn set_webview_focus(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, focus_webview)
    }

    fn set_webview_auto_resize(&self, webview: &str, auto_resize: bool) -> port::Result<()> {
        with_webview_value(&self.record, webview, move |view| {
            platform().set_webview_auto_resize(view, auto_resize)
        })
    }
}

impl Frontend {
    /// Runs work with the native window of the window on the main thread and returns its answer.
    fn with_window<T: Send + 'static>(
        &self,
        work: impl FnOnce(*mut c_void) -> Result<T, String> + Send + 'static,
    ) -> port::Result<T> {
        let window = self.record.window_handle() as usize;
        service::on_main(move || work(window as *mut c_void))
            .map_err(port::Error::from)?
            .map_err(port::Error::from)
    }
}

/// Runs work with the workbench of the window of record in a step of the main thread. A failure of the step is logged at place.
fn with_workbench(
    record: Arc<Record>,
    place: &'static str,
    work: impl FnOnce(&dyn crate::Workbench, &port::Window, &mut gpui_kit::Window, &mut gpui_kit::App)
    + Send
    + 'static,
) -> port::Result<()> {
    service::post(Box::new(move |cx: &mut gpui_kit::App| {
        let workbench = match crate::workbench::current() {
            Ok(workbench) => workbench,
            Err(error) => return soksak_host::application_log::log_error(place, error),
        };
        let Some(handle) = record.root() else {
            return soksak_host::application_log::log_error(
                place,
                format!("window {} has no root", record.label),
            );
        };
        let window = crate::app().window_of(Arc::new(Frontend::new(Arc::clone(&record))));
        // default: a window that ended has no workbench that takes the work, and its close ended the workbench.
        let _ = handle.update(cx, |_, gpui_window, cx| {
            work(&*workbench, &window, gpui_window, cx)
        });
    }))
    .map_err(port::Error::from)
}

/// Answers done after the next frame of the window of record presented, in a later turn of the main thread, and asks the window
/// for that frame; a window that ended answers that it has no frame.
fn after_frame(record: &Arc<Record>, done: PresentationDone) -> port::Result<()> {
    let record = Arc::clone(record);
    service::post(Box::new(move |cx: &mut gpui_kit::App| {
        after_frame_here(&record, Box::new(move |answer| done(answer)), cx)
    }))
    .map_err(port::Error::from)
}

/// Answers done after the next frame of the window of record presented and asks the window for that frame. Call it on the main
/// thread outside an update of the window.
fn after_frame_here(record: &Record, done: crate::frames::Notice, cx: &mut gpui_kit::App) {
    let done = std::rc::Rc::new(std::cell::Cell::new(Some(done)));
    let waiting = std::rc::Rc::clone(&done);
    let asked = record.root().map(|handle| {
        handle.update(cx, move |shell, window, _| {
            match (&shell.painted, waiting.take()) {
                (Some(painted), Some(done)) => crate::frames::after_frame(painted, done, window),
                (None, Some(done)) => {
                    done(Err("the window draws no frames of a workbench".to_string()))
                }
                (_, None) => {}
            }
        })
    });
    if !matches!(asked, Some(Ok(())))
        && let Some(done) = done.take()
    {
        done(Err(format!(
            "the window {} ended before its next frame",
            record.label
        )));
    }
}

/// Gives the workbench that the window of record built its start on a thread of its own, because the start waits for steps of the
/// main thread, and then tells the workbench that the host answers its calls, as `startHeld` of the mygo framework adapter does. A
/// start that the host refused ends as the failure of that start, as a main page whose start document failed; a start whose window
/// closed meanwhile names no window and ends without a failure. shown tells whether the window shows the last frame of an earlier
/// workbench.
fn start_held(record: Arc<Record>, shown: bool) {
    soksak_host::routine::spawn_named("workbench-start", move || {
        let window = crate::app().window_of(Arc::new(Frontend::new(Arc::clone(&record))));
        let delivered = match soksak_host::start::start_workbench(&window, shown) {
            Err(error) if error == soksak_host::start::NO_WINDOW => return,
            Err(error) => {
                soksak_host::application_log::log_error("workbench start", error.clone());
                with_workbench(
                    record,
                    "workbench start",
                    move |workbench, window, gpui_window, cx| {
                        workbench.start_failed(window, error, gpui_window, cx)
                    },
                )
            }
            Ok(()) => with_workbench(
                record,
                "workbench start",
                |workbench, window, gpui_window, cx| workbench.shown(window, gpui_window, cx),
            ),
        };
        if let Err(error) = delivered {
            soksak_host::application_log::log_error("workbench start", error);
        }
    });
}

/// Removes the web view from the record that holds it.
fn self_record_remove(label: &str) {
    if let Some((record, _)) = record_of_webview(label) {
        record.remove_webview(label);
    }
}

#[cfg(test)]
mod background_tests {
    use super::*;
    use soksak_host::framework::Frontend as _;

    // contract: page.start.window-background-from-stored-theme
    #[test]
    fn a_missing_background_leaves_the_webview_as_it_is() {
        let frontend = Frontend::new(Arc::new(Record::new("main".into())));
        assert!(frontend.set_background(None).is_ok());
    }

    // contract: page.start.window-background-from-stored-theme
    #[test]
    fn a_background_without_an_open_webview_names_the_missing_webview() {
        let frontend = Frontend::new(Arc::new(Record::new("main".into())));
        let error = frontend
            .set_background(Some(port::Color(0x10, 0x11, 0x17, 0xff)))
            .expect_err("a window without an open webview has no background to set");
        assert_eq!(format!("{error}"), "webview main is not open");
    }
}
