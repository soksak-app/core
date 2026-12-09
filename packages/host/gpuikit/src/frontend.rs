//! A GPUI window as the Frontend port of the language host library: its native window and the web views of the main page of its
//! system (`MainPage`).

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::platform::{MainPage, View, current as platform};
use crate::service;
use soksak_host::framework::{
    self as port, LogicalPosition, LogicalSize, PlatformWebview, PresentationDone, WebviewBuilder,
    WebviewUrl, WindowEvent,
};

/// A web view of a window. The record reaches the view only on the main thread; the handle lives until `close_webview`
/// drops the view.
struct Webview(View);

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
    /// The window that the host library reads as the window: the native window of the GPUI window that holds the main web view,
    /// or the composition window of the GPUI window (docs/spec/hosts.md#linux-state). open_window fills it.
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
    pub(crate) fn webview(&self, label: &str) -> port::Result<View> {
        locked(&self.webviews, "webviews")
            .get(label)
            .map(|view| view.0)
            .ok_or_else(|| port::Error::from(format!("webview {label} is not open")))
    }

    /// The raw main web view of the window, for the platform layer.
    pub(crate) fn raw_webview(&self, label: &str) -> Option<View> {
        locked(&self.webviews, "webviews")
            .get(label)
            .map(|view| view.0)
    }

    /// Adds the web view with label to the record.
    pub(crate) fn add_webview(&self, label: String, view: View) {
        locked(&self.webviews, "webviews").insert(label, Webview(view));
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

/// Ends the window with label after its close: removes its record, so the host no longer lists the window, forgets its native
/// window, so a later operation of the window fails instead of reading a closed window, and closes each web view of the window,
/// the web views above the main web view first. A web view that its window held ends its page and its web process only when
/// the host drops it, because the web view of wry holds its native web view. Call it on the main thread, which drops the web
/// views; a second call for the same window finds no record and does nothing.
pub(crate) fn end(label: &str) {
    let Some(record) = write_locked(windows(), "windows").remove(label) else {
        return;
    };
    record.set_window(std::ptr::null_mut());
    record.set_host_window(std::ptr::null_mut());
    let mut views: Vec<(String, View)> = locked(&record.webviews, "webviews")
        .drain()
        .map(|(view_label, view)| (view_label, view.0))
        .collect();
    if views.is_empty() {
        return;
    }
    // The main web view holds the label of the window and closes last, after the web views above it.
    views.sort_by_key(|(view_label, _)| view_label == label);
    match page() {
        Ok(page) => {
            for (_, view) in views {
                page.close_webview(view);
            }
        }
        Err(error) => soksak_host::application_log::log_error("window close", error),
    }
}

/// Ends every window that still has a record, as `end` ends one: the quit of the adapter closes the web views of the windows before
/// GPUI ends the application, as the Tauri adapter drops its web views with its windows, so no web view outlives the host with
/// its native web view open. Call it on the main thread.
pub(crate) fn end_all() {
    let labels: Vec<String> = read_locked(windows(), "windows").keys().cloned().collect();
    for label in labels {
        end(&label);
    }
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

/// The main page of the system, which every window with a web view has.
fn page() -> Result<&'static dyn MainPage, String> {
    platform()
        .main_page()
        .ok_or_else(|| "the system shows no main page, so a window holds no web view".to_string())
}

/// Runs the work with the native web view with label on the main thread and returns its answer.
fn with_webview_value<T: Send + 'static>(
    record: &Arc<Record>,
    label: &str,
    work: impl FnOnce(&'static dyn MainPage, View) -> Result<T, String> + Send + 'static,
) -> port::Result<T> {
    // A label that is not open is refused at once. The view itself is read in the step that uses it: a close runs on the main
    // thread too, so a view read before the step could be a view that a close of an earlier step dropped.
    record.webview(label)?;
    let record = Arc::clone(record);
    let label = label.to_string();
    service::on_main(move || {
        let view = record.webview(&label).map_err(|error| error.to_string())?;
        work(page()?, view)
    })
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
        let label = self.record.label.clone();
        with_webview_value(&self.record, &label, move |page, view| {
            page.set_background(view, background)
        })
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
        if first && platform().main_page().is_none() {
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
        if platform().main_page().is_none() {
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
        with_webview_value(&self.record, &label, move |page, view| {
            page.evaluate(view, &script)
        })
    }

    fn emit_webviews(&self, name: &str, payload: serde_json::Value) -> port::Result<()> {
        // The web views are read and sent the event in one step of the main thread, where they close too, so the event reaches
        // each web view that is open in that step, and a web view that closed before it is not sent the event, as the event of
        // a window of Tauri reaches its open web views.
        let script = event_script(name, &payload)?;
        let record = Arc::clone(&self.record);
        service::on_main(move || {
            let views: Vec<View> = locked(&record.webviews, "webviews")
                .values()
                .map(|view| view.0)
                .collect();
            if views.is_empty() {
                return Ok(());
            }
            let page = page()?;
            views
                .into_iter()
                .try_for_each(|view| page.evaluate(view, &script))
        })
        .map_err(port::Error::from)?
        .map_err(port::Error::from)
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
        if platform().main_page().is_none() {
            return after_frame(&self.record, done);
        }
        let label = self.record.label.clone();
        with_webview_value(&self.record, &label, move |page, view| {
            let view = page.platform_webview(view)?;
            soksak_host::platform::current()?
                .after_presentation(&view, Box::new(move || done(Ok(()))))
        })
    }

    /// The input notice. A main page handled a pointer input when the receipt of the platform answered; the workbench of a window
    /// without a main page reads it in the next frame that it builds, so done runs after a frame that the window draws after the
    /// call presented (docs/spec/exposure.md#methods).
    fn after_input(&self, done: PresentationDone) -> port::Result<()> {
        if platform().main_page().is_none() {
            return after_frame(&self.record, done);
        }
        done(Ok(()));
        Ok(())
    }

    /// Gives pointer input to the workbench that GPUI draws through `Window::dispatch_event` (docs/spec/exposure.md#methods).
    fn input_pointer(
        &self,
        pointer: &soksak_host::platform::Pointer,
    ) -> port::Result<soksak_host::platform::Delivery> {
        match pointer_input(pointer) {
            Ok(event) => self.dispatch(event),
            Err(reason) => Ok(soksak_host::platform::Delivery::Rejected(reason)),
        }
    }

    /// Gives key input to the workbench that GPUI draws through `Window::dispatch_event`.
    fn input_key(
        &self,
        key: &soksak_host::platform::Key,
    ) -> port::Result<soksak_host::platform::Delivery> {
        match key_input(key) {
            Ok(event) => self.dispatch(event),
            Err(reason) => Ok(soksak_host::platform::Delivery::Rejected(reason)),
        }
    }

    /// Types the insert step of a composition into the workbench that GPUI draws, as `Window::dispatch_keystroke` types a
    /// keystroke; GPUI content takes no marked text, so another step finds no client.
    fn input_text(
        &self,
        text: &soksak_host::platform::TextInput,
    ) -> port::Result<soksak_host::platform::Delivery> {
        let keystroke = match text_keystroke(text) {
            Ok(keystroke) => keystroke,
            Err(reason) => return Ok(soksak_host::platform::Delivery::Rejected(reason)),
        };
        let typed = self.in_window(move |window, cx| window.dispatch_keystroke(keystroke, cx))?;
        Ok(if typed {
            soksak_host::platform::Delivery::Delivered
        } else {
            soksak_host::platform::Delivery::Rejected(
                "no view of the workbench took the text".into(),
            )
        })
    }

    /// The drawing notice of the main page: the rendering update of the page that shows the drawing of ticket presented.
    /// The workbench of a window without a main page draws the preparation of the open transaction in the next frame of the window,
    /// so the presentation notice of that frame is the presentation of the drawing of ticket.
    fn after_drawn(&self, ticket: u64, done: PresentationDone) -> port::Result<()> {
        if platform().main_page().is_none() {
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
        if platform().main_page().is_none() {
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
        let label = self.record.label.clone();
        with_webview_value(&self.record, &label, move |page, view| {
            let view = page.platform_webview(view)?;
            soksak_host::platform::current()?.main_presentation(&view)
        })
        .map(|block| block as *mut c_void)
    }

    /// Reloads the main page. A window without a main page ends its workbench and builds it again, and a window that the host
    /// showed starts the new workbench at once, while it shows the last frame of the previous one.
    fn start_workbench(&self) -> port::Result<()> {
        if platform().main_page().is_some() {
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
        if platform().main_page().is_none() {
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
        platform()
            .main_page()
            .is_none()
            .then(|| self.record.frames())
    }

    fn add_child(
        &self,
        builder: WebviewBuilder,
        position: LogicalPosition,
        size: LogicalSize,
    ) -> port::Result<String> {
        let WebviewUrl::External(url) = builder.url;
        let label = builder.label;
        let background = builder.background_color;
        let focused = builder.focused;
        let record = Arc::clone(&self.record);
        let added = label.clone();
        let created = service::on_main(move || {
            // The main view is read, and the child is added to the record, in the step that creates the child, as every other
            // step reads its view: no step reads a main view that a close dropped or misses a child that exists.
            let main = record
                .webview(&record.label)
                .map_err(|error| error.to_string())?;
            let view = page()?.add_child(
                main,
                added.clone(),
                url,
                background,
                focused,
                position,
                size,
            )?;
            record.add_webview(added, view);
            Ok::<(), String>(())
        })
        .map_err(port::Error::from)?;
        created.map_err(|error| {
            soksak_host::application_log::log_error("add child webview", error);
            port::Error::from("the child web view could not be created")
        })?;
        Ok(label)
    }

    fn with_webview(
        &self,
        webview: &str,
        work: Box<dyn FnOnce(PlatformWebview) + Send>,
    ) -> port::Result<()> {
        with_webview_value(&self.record, webview, move |page, view| {
            page.platform_webview(view).map(work)
        })
    }

    fn reload(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, |page, view| page.reload(view))
    }

    fn eval(&self, webview: &str, script: &str) -> port::Result<()> {
        let script = script.to_string();
        with_webview_value(&self.record, webview, move |page, view| {
            page.evaluate(view, &script)
        })
    }

    fn navigate(&self, webview: &str, url: url::Url) -> port::Result<()> {
        let url = url.to_string();
        with_webview_value(&self.record, webview, move |page, view| {
            page.navigate(view, &url)
        })
    }

    fn url(&self, webview: &str) -> port::Result<url::Url> {
        with_webview_value(&self.record, webview, |page, view| page.url(view))
    }

    fn close_webview(&self, webview: &str) -> port::Result<()> {
        // The view is read, removed and dropped in one step of the main thread, so no earlier step dropped it and no later step
        // reads it.
        let removed = webview.to_string();
        with_webview_value(&self.record, webview, move |page, view| {
            self_record_remove(&removed);
            page.close_webview(view);
            Ok(())
        })
    }

    fn show_webview(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, |page, view| {
            page.set_visible(view, true)
        })
    }

    fn hide_webview(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, |page, view| {
            page.set_visible(view, false)
        })
    }

    fn set_webview_focus(&self, webview: &str) -> port::Result<()> {
        with_webview_value(&self.record, webview, |page, view| page.focus(view))
    }

    fn set_webview_auto_resize(&self, webview: &str, auto_resize: bool) -> port::Result<()> {
        with_webview_value(&self.record, webview, move |page, view| {
            page.set_webview_auto_resize(view, auto_resize)
        })
    }
}

impl Frontend {
    /// Gives event to the GPUI window in a step of the main thread.
    fn dispatch(
        &self,
        event: gpui_kit::PlatformInput,
    ) -> port::Result<soksak_host::platform::Delivery> {
        self.in_window(move |window, cx| {
            // default: the result tells whether a handler stopped the event, which the delivery does not report.
            let _ = window.dispatch_event(event, cx);
        })?;
        Ok(soksak_host::platform::Delivery::Delivered)
    }

    /// Runs work with the GPUI window of the window in a step of the main thread and returns its answer.
    fn in_window<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> T + Send + 'static,
    ) -> port::Result<T> {
        let record = Arc::clone(&self.record);
        service::update(move |cx| {
            let handle = record
                .root()
                .ok_or_else(|| format!("window {} has no root", record.label))?;
            handle
                .update(cx, move |_, window, cx| work(window, cx))
                .map_err(|_| format!("window {} ended before its input", record.label))
        })
        .map_err(port::Error::from)?
        .map_err(port::Error::from)
    }

    /// Runs work with the native window of the window on the main thread and returns its answer.
    fn with_window<T: Send + 'static>(
        &self,
        work: impl FnOnce(*mut c_void) -> Result<T, String> + Send + 'static,
    ) -> port::Result<T> {
        // The window is read in the step that uses it: the end of the window runs on the main thread too and forgets it.
        let record = Arc::clone(&self.record);
        service::on_main(move || {
            let window = record.window_handle();
            if window.is_null() {
                return Err(format!("window {} is closed", record.label()));
            }
            work(window)
        })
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
        after_frame_here(&record, done, cx)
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

/// The GPUI event of a pointer input of the exposure at its point in logical pixels: a move without and a drag with its button, a
/// press and a release with its button and click count, and a scroll of its pixel delta (docs/spec/exposure.md#methods).
pub(crate) fn pointer_input(
    pointer: &soksak_host::platform::Pointer,
) -> Result<gpui_kit::PlatformInput, String> {
    use gpui_kit::{MouseButton, PlatformInput, point, px};
    let button = match pointer.button {
        0 => MouseButton::Left,
        1 => MouseButton::Right,
        other => return Err(format!("unknown button {other}")),
    };
    let position = point(px(pointer.x as f32), px(pointer.y as f32));
    let click_count = pointer.clicks.max(1) as usize;
    Ok(match pointer.phase {
        0 | 2 => PlatformInput::MouseMove(gpui_kit::MouseMoveEvent {
            position,
            pressed_button: (pointer.phase == 2).then_some(button),
            ..Default::default()
        }),
        1 => PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
            button,
            position,
            click_count,
            ..Default::default()
        }),
        3 => PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
            button,
            position,
            click_count,
            ..Default::default()
        }),
        4 => PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position,
            delta: gpui_kit::ScrollDelta::Pixels(point(
                px(pointer.delta_x as f32),
                px(pointer.delta_y as f32),
            )),
            ..Default::default()
        }),
        other => return Err(format!("unknown phase {other}")),
    })
}

/// The GPUI name of a key name of the exposure, or of one character, which GPUI names in lower case.
fn gpui_key_name(key: &str) -> Option<String> {
    let named = match key {
        "Enter" => "enter",
        "Tab" => "tab",
        "Escape" => "escape",
        "Backspace" => "backspace",
        "Delete" => "delete",
        "Space" => "space",
        "ArrowLeft" => "left",
        "ArrowRight" => "right",
        "ArrowUp" => "up",
        "ArrowDown" => "down",
        "Home" => "home",
        "End" => "end",
        "PageUp" => "pageup",
        "PageDown" => "pagedown",
        _ => {
            let mut characters = key.chars();
            return match (characters.next(), characters.next()) {
                (Some(character), None) => Some(character.to_lowercase().collect()),
                _ => None,
            };
        }
    };
    Some(named.to_string())
}

/// The GPUI event of a key input of the exposure: `KeyDown` or `KeyUp` of the GPUI name of the key with its modifiers (1 Shift,
/// 2 Control, 4 Option, 8 Command, which is the platform modifier of GPUI), and as the typed character its text, or else the
/// character of a key without Control or Command, a space for Space.
pub(crate) fn key_input(
    key: &soksak_host::platform::Key,
) -> Result<gpui_kit::PlatformInput, String> {
    let name = gpui_key_name(&key.key).ok_or("unknown key name")?;
    let modifiers = gpui_kit::Modifiers {
        shift: key.modifiers & 1 != 0,
        control: key.modifiers & 2 != 0,
        alt: key.modifiers & 4 != 0,
        platform: key.modifiers & 8 != 0,
        function: false,
    };
    let typed = match key.text.as_deref() {
        Some(text) if !text.is_empty() => Some(text.to_string()),
        _ if modifiers.control || modifiers.platform => None,
        _ if key.key == "Space" => Some(" ".to_string()),
        _ if key.key.chars().count() == 1 => Some(key.key.clone()),
        _ => None,
    };
    let keystroke = gpui_kit::Keystroke {
        modifiers,
        key: name,
        key_char: typed,
    };
    Ok(if key.down {
        gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        })
    } else {
        gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke })
    })
}

/// The keystroke that types the insert step of a composition. GPUI content takes no marked text, so a mark or an unmark step and an
/// insert without text are refused.
pub(crate) fn text_keystroke(
    text: &soksak_host::platform::TextInput,
) -> Result<gpui_kit::Keystroke, String> {
    use soksak_host::platform::TextPhase;
    match (text.phase, text.text.as_deref()) {
        (TextPhase::Insert, Some(typed)) if !typed.is_empty() => Ok(gpui_kit::Keystroke {
            modifiers: gpui_kit::Modifiers::default(),
            key: typed.to_string(),
            key_char: Some(typed.to_string()),
        }),
        (TextPhase::Insert, _) => Err("an insert step without text types nothing".into()),
        _ => Err("the workbench of GPUI takes no marked text".into()),
    }
}

/// Removes the web view from the record that holds it.
fn self_record_remove(label: &str) {
    if let Some((record, _)) = record_of_webview(label) {
        record.remove_webview(label);
    }
}

#[cfg(test)]
#[path = "../tests/frontend/frontend_test.rs"]
mod frontend_test;
