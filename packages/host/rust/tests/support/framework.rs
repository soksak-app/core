//! A framework of the tests: it names the application and runs a task at once. Its window has only the presentation notice
//! and the settled presentation.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use crate::framework::{
    AppHandle, BlockingBody, BlockingTask, Color, Error, Framework, Frontend, LogicalPosition,
    LogicalSize, PlatformWebview, PresentationDone, Result, WebviewBuilder, Window, WindowEvent,
    WindowOptions,
};
use crate::window_frames::WindowFrames;

/// The display name of the test framework, the end of a window title.
pub const DISPLAY_NAME: &str = "Fixture";

/// A task that the framework runs.
pub type Task = Box<dyn FnOnce() + Send>;

/// The framework of the tests. A task that a test queued runs before the next post, as the main thread runs a task that
/// was queued ahead of the posted one.
#[derive(Default)]
pub struct Fixture {
    queued: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    // The loop of the main thread of a test that runs its posts there (post_to); without it a post runs at once on its caller.
    main: Mutex<Option<(std::thread::ThreadId, Sender<Task>)>>,
    callback_guard: Mutex<Option<Arc<Mutex<()>>>>,
    windows: Mutex<Vec<Arc<dyn Frontend>>>,
    // save_answer is the path that the save panel answers; saves records the suggested name and the folder of each panel that
    // was shown, as `<name> in <folder>`, the folder empty when the panel names none.
    save_answer: Mutex<Option<PathBuf>>,
    saves: Mutex<Vec<String>>,
    /// Whether the windows of the framework draw the workbench in native UI and have no main page.
    without_main_page: bool,
}

impl Fixture {
    pub fn hold_callback(&self, guard: Arc<Mutex<()>>) {
        *self.callback_guard.lock().unwrap() = Some(guard);
    }
    /// Lists frontend among the windows of the framework.
    /// Sets the path that the next save panels answer, or None when the person cancels them.
    pub fn answer_save(&self, chosen: Option<PathBuf>) {
        *self
            .save_answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = chosen;
    }

    /// The suggested names and folders of the save panels shown so far, in order, each as `<name> in <folder>`.
    pub fn saves(&self) -> Vec<String> {
        self.saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn add_window(&self, frontend: Arc<dyn Frontend>) {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(frontend);
    }
    /// Runs task before the next post.
    pub fn queue(&self, task: impl FnOnce() + Send + 'static) {
        *self.queued.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(task));
    }
    /// Sends each later post from another thread to main, the loop of the main thread of the test, which is the thread that
    /// calls this, and runs a post of that thread at once, as the framework of an application does on its main thread.
    // The tests of the library run every post at once; only the main-thread tests of the feature host-test call it.
    #[allow(dead_code)]
    pub fn post_to(&self, main: Sender<Task>) {
        *self.main.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((std::thread::current().id(), main));
    }
}

impl Framework for Fixture {
    fn application_name(&self) -> &'static str {
        "fixture"
    }

    fn display_name(&self) -> &'static str {
        DISPLAY_NAME
    }

    fn main_page(&self) -> bool {
        !self.without_main_page
    }

    fn post(&self, task: Box<dyn FnOnce() + Send>) -> Result<()> {
        let callback = self.callback_guard.lock().unwrap().clone();
        let _held = callback.as_ref().map(|guard| guard.lock().unwrap());
        let queued = self
            .queued
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let main = self
            .main
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some((thread, main)) = main
            && thread != std::thread::current().id()
        {
            return main
                .send(Box::new(move || {
                    if let Some(queued) = queued {
                        queued();
                    }
                    task();
                }))
                .map_err(|_| Error::from("the main thread of the test ended before a post"));
        }
        if let Some(queued) = queued {
            queued();
        }
        task();
        Ok(())
    }

    fn spawn_blocking(&self, task: BlockingBody) -> BlockingTask {
        let value = task();
        Box::pin(async { Ok(value) })
    }

    fn quit(&self) {}

    fn config_dir(&self) -> Result<PathBuf> {
        Err(Error::from(
            "the test framework has no configuration directory",
        ))
    }

    fn data_dir(&self) -> Result<PathBuf> {
        Err(Error::from("the test framework has no data directory"))
    }

    fn home_dir(&self) -> Result<PathBuf> {
        Err(Error::from("the test framework has no home directory"))
    }

    fn choose_folder(&self, _window: &Window, _title: &str) -> Result<Option<PathBuf>> {
        Ok(None)
    }

    fn save_file(
        &self,
        _window: &Window,
        name: &str,
        directory: Option<&Path>,
    ) -> Result<Option<PathBuf>> {
        let folder = directory
            .map(|folder| folder.display().to_string())
            .unwrap_or_default();
        self.saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{name} in {folder}"));
        Ok(self
            .save_answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }

    fn set_menu(&self, _menus: Vec<crate::menu::Menu>) -> Result<()> {
        Ok(())
    }

    fn install_dock(
        &self,
        _new_window_title: &str,
        _new_window: Box<dyn Fn()>,
        _open_link: Box<dyn Fn(String)>,
    ) -> Result<()> {
        Ok(())
    }

    fn new_window(&self, _options: WindowOptions) -> Result<Arc<dyn Frontend>> {
        Err(Error::from("the test framework has no window"))
    }

    fn windows(&self) -> Vec<Arc<dyn Frontend>> {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    // The window of a label is the window that the test added with add_window, so the root webview of the window resolves.
    fn get_webview(&self, label: &str) -> Option<(Arc<dyn Frontend>, String)> {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|frontend| frontend.name() == label)
            .map(|frontend| (frontend.clone(), label.to_string()))
    }
}

/// The native window handle of [`FixtureFrontend`].
pub const WINDOW: usize = 0x10;

/// A listener of the window events of a fixture window.
type WindowListener = Box<dyn Fn(&WindowEvent) + Send + Sync>;

/// A window of the tests. The test takes each presentation notice that the library asks for, and calls it back when it wants
/// the state to present. The value of its settled presentation stands for the block; a window without one fails with the
/// text it holds.
pub struct FixtureFrontend {
    notices: Sender<PresentationDone>,
    asked: Mutex<Receiver<PresentationDone>>,
    /// The ticket of each drawing notice that the library asked for, in order.
    drawn: Mutex<Vec<u64>>,
    presentation: std::result::Result<usize, String>,
    native: std::result::Result<usize, String>,
    /// The listeners of the window events that the application registers for the window.
    listeners: Mutex<Vec<WindowListener>>,
    /// Whether a page receives the events of the window; a window without one refuses each event.
    page: bool,
    /// The window identifier, which is the label of the window.
    name: String,
    /// The native main webview of the window, which `with_webview` hands to the work of its label.
    main: Option<usize>,
    /// Whether the window is a real window of the platform, which reports the scale of the standard display.
    scaled: bool,
    /// The frames of a window whose workbench the host draws, or None for a window whose main page draws it.
    frames: Option<Arc<WindowFrames>>,
    /// The receiver of each event that the window delivers to its workbench, with its name and payload.
    events: Option<Sender<(String, serde_json::Value)>>,
    /// Whether the events of the web views of the window reach only its web views, as on gpuikit, which delivers them to its
    /// page web views and not to its workbench; otherwise they reach the workbench as on Tauri.
    webview_events_apart: bool,
    /// The own address of a window without a main page, or None for a window whose main page holds its address.
    address: Mutex<Option<String>>,
}

/// The error of a call that the window of the tests does not hold.
fn absent() -> Error {
    Error::from("the test window has no such state")
}

impl FixtureFrontend {
    /// A window whose settled presentation has the value presentation.
    pub fn new(presentation: std::result::Result<usize, String>) -> Self {
        let (notices, asked) = mpsc::channel();
        Self {
            notices,
            asked: Mutex::new(asked),
            drawn: Mutex::new(Vec::new()),
            presentation,
            native: Ok(WINDOW),
            page: false,
            webview_events_apart: false,
            name: "fixture".to_string(),
            main: None,
            scaled: false,
            listeners: Mutex::new(Vec::new()),
            frames: None,
            events: None,
            address: Mutex::new(None),
        }
    }

    /// Delivers the destruction of the window to its listeners, as the platform does when the native window closes.
    pub fn destroyed(&self) {
        for listener in self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            listener(&WindowEvent::Destroyed);
        }
    }

    /// A window whose native window is the real window native, which the platform of the test created on the main thread, and
    /// whose settled presentation has the value presentation. Its name is the label of the window.
    pub fn with_native(native: usize, presentation: std::result::Result<usize, String>) -> Self {
        Self {
            native: Ok(native),
            ..Self::new(presentation)
        }
    }

    /// A window whose native window is the real window native and whose main webview is the real webview main, which the
    /// platform of the test created on the main thread. Its name is the label of the window.
    pub fn with_main_webview(
        native: usize,
        main: usize,
        presentation: std::result::Result<usize, String>,
    ) -> Self {
        Self {
            main: Some(main),
            scaled: true,
            listeners: Mutex::new(Vec::new()),
            // The main page of the window receives the events of the window, such as the page-ready event of its first commit.
            page: true,
            ..Self::with_native(native, presentation)
        }
    }

    /// The window name that has no native window, so no step reaches the platform.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_string(),
            ..Self::without_native_window("the test window has no native window")
        }
    }

    /// The window named name without a main page at address, which has no native window.
    pub fn at_address(name: &str, address: &str) -> Self {
        Self {
            address: Mutex::new(Some(address.to_string())),
            ..Self::named(name)
        }
    }

    /// A window whose page receives its events and that has no native window, so no step reaches the platform.
    pub fn with_page() -> Self {
        Self {
            page: true,
            ..Self::without_native_window("the test window has no native window")
        }
    }

    /// A window whose workbench the host draws and counts in frames, and that has no native window.
    pub fn with_frames(frames: Arc<WindowFrames>) -> Self {
        Self {
            frames: Some(frames),
            ..Self::without_native_window("the test window has no native window")
        }
    }

    /// The window named name whose workbench receives its events and sends each of them to events, and that has no native
    /// window.
    pub fn with_events(name: &str, events: Sender<(String, serde_json::Value)>) -> Self {
        Self {
            events: Some(events),
            page: true,
            ..Self::named(name)
        }
    }

    /// The window named name whose workbench receives the events of the window and sends each to events, and whose web view events
    /// reach only its web views, none here, as the page web views of a gpuikit window; it has no native window.
    pub fn with_workbench_events(name: &str, events: Sender<(String, serde_json::Value)>) -> Self {
        Self {
            webview_events_apart: true,
            ..Self::with_events(name, events)
        }
    }

    /// A window whose native window is the real window native and whose workbench receives its events, as a window without a main
    /// page receives them.
    pub fn with_native_workbench(native: usize) -> Self {
        Self {
            page: true,
            scaled: true,
            ..Self::with_native(native, Ok(1))
        }
    }

    /// A window whose native window fails with error, so a read of native window state ends before it reaches the platform.
    pub fn without_native_window(error: &str) -> Self {
        Self {
            native: Err(error.to_string()),
            ..Self::new(Ok(1))
        }
    }

    /// The ticket of each drawing notice that the library asked for, in order.
    pub fn drawn(&self) -> Vec<u64> {
        self.drawn
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Waits for the next presentation notice that the library asks for.
    pub fn notice(&self) -> PresentationDone {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv()
            .expect("the library asks for the presentation notice of the Frontend")
    }
}

impl Frontend for FixtureFrontend {
    fn name(&self) -> &str {
        &self.name
    }

    fn title(&self) -> Result<String> {
        Err(absent())
    }

    fn set_title(&self, _title: &str) -> Result<()> {
        Err(absent())
    }

    fn set_background(&self, _background: Option<Color>) -> Result<()> {
        Err(absent())
    }

    // A window with a main webview of the platform is a real native window, which the show of a new window puts on the screen
    // through the show of the platform interface of the host.
    fn show(&self) -> Result<()> {
        if self.main.is_none() {
            return Err(absent());
        }
        let window = self.native.clone().map_err(Error::from)?;
        crate::host_platform::current()
            .and_then(|platform| platform.show_window(window as crate::host_platform::Handle))
            .map_err(Error::from)
    }

    fn focus(&self) -> Result<()> {
        Err(absent())
    }

    fn is_focused(&self) -> Result<bool> {
        Err(absent())
    }

    fn close(&self) -> Result<()> {
        Err(absent())
    }

    // A real window of the platform, with a main webview or a workbench of its own, reports the scale of the standard display,
    // which the layout of the test windows aligns to. The layout asserts nothing about the scale, so the value is the one a
    // standard display reports.
    fn scale_factor(&self) -> Result<f64> {
        if self.scaled { Ok(1.0) } else { Err(absent()) }
    }

    fn size(&self) -> Result<LogicalSize> {
        Err(absent())
    }

    fn position(&self) -> Result<LogicalPosition> {
        Err(absent())
    }

    fn set_size(&self, _size: LogicalSize) -> Result<()> {
        Err(absent())
    }

    fn set_position(&self, _position: LogicalPosition) -> Result<()> {
        Err(absent())
    }

    fn maximize(&self) -> Result<()> {
        Err(absent())
    }

    fn unmaximize(&self) -> Result<()> {
        Err(absent())
    }

    fn is_maximized(&self) -> Result<bool> {
        Err(absent())
    }

    fn is_fullscreen(&self) -> Result<bool> {
        Err(absent())
    }

    fn is_minimized(&self) -> Result<bool> {
        Err(absent())
    }

    fn native_window(&self) -> Result<*mut c_void> {
        self.native
            .clone()
            .map(|window| window as *mut c_void)
            .map_err(Error::from)
    }

    fn webviews(&self) -> Vec<String> {
        Vec::new()
    }

    fn emit(&self, name: &str, payload: serde_json::Value) -> Result<()> {
        if !self.page {
            return Err(absent());
        }
        match &self.events {
            Some(events) => events
                .send((name.to_string(), payload))
                .map_err(|error| Error::from(error.to_string())),
            None => Ok(()),
        }
    }

    fn emit_webviews(&self, name: &str, payload: serde_json::Value) -> Result<()> {
        if self.webview_events_apart {
            return Ok(());
        }
        self.emit(name, payload)
    }

    fn on_window_event(&self, listener: Box<dyn Fn(&WindowEvent) + Send + Sync>) {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(listener);
    }

    fn on_closing(&self, _hook: Box<dyn Fn() -> bool + Send + Sync>) {}

    fn after_presentation(&self, done: PresentationDone) -> Result<()> {
        self.notices
            .send(done)
            .map_err(|error| Error::from(error.to_string()))
    }

    fn after_drawn(&self, ticket: u64, done: PresentationDone) -> Result<()> {
        self.drawn
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ticket);
        self.notices
            .send(done)
            .map_err(|error| Error::from(error.to_string()))
    }

    /// The test takes the input notice as it takes a presentation notice, and calls it back when the workbench handled the input.
    fn after_input(&self, done: PresentationDone) -> Result<()> {
        self.notices
            .send(done)
            .map_err(|error| Error::from(error.to_string()))
    }

    fn settled_presentation(&self) -> Result<*mut c_void> {
        self.presentation
            .clone()
            .map(|block| block as *mut c_void)
            .map_err(Error::from)
    }

    fn start_workbench(&self) -> Result<()> {
        Err(absent())
    }

    fn call_workbench(&self, _script: &str) -> Result<()> {
        Err(absent())
    }

    fn address(&self) -> Option<String> {
        self.address
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set_address(&self, address: &str) {
        *self.address.lock().unwrap_or_else(PoisonError::into_inner) = Some(address.to_string());
    }

    fn frames(&self) -> Option<Arc<WindowFrames>> {
        self.frames.clone()
    }

    fn add_child(
        &self,
        _builder: WebviewBuilder,
        _position: LogicalPosition,
        _size: LogicalSize,
    ) -> Result<String> {
        Err(absent())
    }

    fn with_webview(
        &self,
        webview: &str,
        work: Box<dyn FnOnce(PlatformWebview) + Send>,
    ) -> Result<()> {
        // Only the main webview of a window with a real native window has a platform handle; the other labels have none.
        match (self.main, self.native.as_ref(), webview == self.name) {
            (Some(main), Ok(native), true) => {
                work(PlatformWebview {
                    webview: main as *mut c_void,
                    controller: std::ptr::null_mut(),
                    window: *native as *mut c_void,
                });
                Ok(())
            }
            _ => Err(absent()),
        }
    }

    fn reload(&self, _webview: &str) -> Result<()> {
        Err(absent())
    }

    fn eval(&self, _webview: &str, _script: &str) -> Result<()> {
        Err(absent())
    }

    fn navigate(&self, _webview: &str, _url: url::Url) -> Result<()> {
        Err(absent())
    }

    fn url(&self, _webview: &str) -> Result<url::Url> {
        Err(absent())
    }

    fn close_webview(&self, _webview: &str) -> Result<()> {
        Err(absent())
    }

    fn show_webview(&self, _webview: &str) -> Result<()> {
        Err(absent())
    }

    fn hide_webview(&self, _webview: &str) -> Result<()> {
        Err(absent())
    }

    fn set_webview_focus(&self, _webview: &str) -> Result<()> {
        Err(absent())
    }

    fn set_webview_auto_resize(&self, _webview: &str, _auto_resize: bool) -> Result<()> {
        Err(absent())
    }
}

/// The application of the test framework. The first application of the test process names the host.
pub fn application() -> AppHandle {
    AppHandle::new(Arc::new(Fixture::default()))
}

/// The application of a framework whose windows draw the workbench in native UI and have no main page.
pub fn application_without_main_page() -> AppHandle {
    AppHandle::new(Arc::new(Fixture {
        without_main_page: true,
        ..Fixture::default()
    }))
}

/// The application of a framework without a main page that the test holds to add its windows.
pub fn application_without_main_page_held() -> (AppHandle, Arc<Fixture>) {
    let framework = Arc::new(Fixture {
        without_main_page: true,
        ..Fixture::default()
    });
    (AppHandle::new(framework.clone()), framework)
}

/// The application of a framework that the test holds to queue main-thread tasks.
pub fn application_with_queue() -> (AppHandle, Arc<Fixture>) {
    let framework = Arc::new(Fixture::default());
    (AppHandle::new(framework.clone()), framework)
}
