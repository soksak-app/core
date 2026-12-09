//! The document regions of the surface hosts (docs/spec/native-surfaces.md#document-regions-on-windows), and the core root and the
//! view import map of the views (docs/spec/plugin-processes.md, rule 4). A document region is a hidden child window of the class
//! `soksak-document` in its surface host, whose handle is the region, with a WebView2 controller of windowed hosting in it that arrives
//! in a later turn. The application sets the core root and the import map at its start; the core root answers only the requests of a
//! view, with the plugin of its view configuration, and the import map goes into the page of a view. Windows creates no view yet, so the
//! platform stores both for the resource request handler of the WebView2 of a view. Call the region functions on the UI thread, which
//! owns the windows and the COM objects of WebView2.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock, PoisonError};

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetParent, RegisterClassExW,
    SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow, WINDOW_EX_STYLE,
    WM_NCDESTROY, WM_SIZE, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
};
use ::windows::core::Interface;
use ::windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};
use base64::Engine;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    COREWEBVIEW2_WEB_ERROR_STATUS, CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2,
    ICoreWebView2_13, ICoreWebView2Controller, ICoreWebView2Environment,
    ICoreWebView2EnvironmentOptions,
};
use webview2_com::{
    ContentLoadingEventHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DocumentTitleChangedEventHandler,
    ExecuteScriptCompletedHandler, HistoryChangedEventHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, SourceChangedEventHandler, take_pwstr,
};

use super::super::{CoreRootResolver, DocumentOptions, Handle, Insets};
use super::application_log::log_error;
use super::ui_thread::error;

/// The resolver of the core root. The application sets one at its start, and it stays for the process.
static CORE_ROOT: OnceLock<CoreRootResolver> = OnceLock::new();
/// The view import map of the application.
static VIEW_IMPORT_MAP: Mutex<Option<String>> = Mutex::new(None);

/// Registers the resolver of the core root; a second registration is refused.
pub fn set_core_root(resolve: CoreRootResolver) -> Result<(), String> {
    CORE_ROOT
        .set(resolve)
        .map_err(|_| "the core root resolver is already set".to_string())
}

/// Sets the view import map that the page of each view receives.
pub fn set_view_import_map(map: &str) -> Result<(), String> {
    *VIEW_IMPORT_MAP
        .lock()
        // default: a lock that a panicking thread poisoned still holds the map, which this call replaces; the panic hook records
        // the panic.
        .unwrap_or_else(PoisonError::into_inner) = Some(map.to_string());
    Ok(())
}

/// The class of the document windows.
const CLASS: PCWSTR = w!("soksak-document");

/// One document region: its controller once it arrived, the address, the zoom factor and the color scheme that it applies when the
/// controller arrives, whether its background is enabled with the count of its stills, which drops a still that a later one replaced,
/// whether a still covers it, its state and the receiver of its state, the plugin of its surface with its installed folder, which the
/// soksak scheme serves, whether it is a view, to which the scheme also serves the core root, whether the world of its script exists (it loads nothing before), the channel of that script with the context of
/// its world, the receivers of the channel, and its binary store, which goes with the region.
struct Region {
    controller: RefCell<Option<ICoreWebView2Controller>>,
    pending: RefCell<Option<String>>,
    zoom: Cell<Option<f64>>,
    dark: Cell<Option<bool>>,
    blurred: Cell<bool>,
    stilled: Cell<bool>,
    capture: Cell<u64>,
    state: RefCell<DocumentState>,
    changed: Rc<dyn Fn(String)>,
    plugin: String,
    folder: String,
    view: bool,
    opened: Cell<bool>,
    channel: RefCell<channel::Channel>,
    world: RefCell<channel::WorldContext>,
    receivers: channel::Receivers,
    binaries: RefCell<binary::Store>,
}

/// The state of a document region (docs/spec/native-surfaces.md#document-regions-on-windows): the fields of the state of the other
/// systems, kept from the navigation events of its WebView2, the navigation id of the last started navigation, the history that the
/// host keeps because WebView2 exposes no back-forward list, whether that history was restored, from which on it moves by host visits,
/// and the entry of the visit that runs.
pub(super) struct DocumentState {
    url: String,
    title: String,
    loading: bool,
    progress: f64,
    can_go_back: bool,
    can_go_forward: bool,
    error: Option<String>,
    navigations: u64,
    navigation: Option<u64>,
    entries: Vec<(String, String)>,
    index: i64,
    restored: bool,
    visiting: Option<usize>,
    scroll: (f64, f64),
    link: String,
}

/// The refusal of a restore into a region that has loaded or waits to load a document.
pub(super) const RESTORE_LOADED: &str = "the document region has already loaded a document";
/// The refusal of a restore of a value that is not base64.
const RESTORE_NOT_BASE64: &str = "the interactionState is not base64";
/// The refusal of a restore of a value whose history cannot be loaded.
const RESTORE_REFUSED: &str = "the web view refused the interactionState";

impl DocumentState {
    /// The state before the first load: nothing loaded and an empty history at index -1.
    pub(super) fn new() -> Self {
        Self {
            url: String::new(),
            title: String::new(),
            loading: false,
            progress: 0.0,
            can_go_back: false,
            can_go_forward: false,
            error: None,
            navigations: 0,
            navigation: None,
            entries: Vec::new(),
            index: -1,
            restored: false,
            visiting: None,
            scroll: (0.0, 0.0),
            link: String::new(),
        }
    }

    /// The address of the document.
    pub(super) fn url(&self) -> &str {
        &self.url
    }

    /// The script of the main frame reported its scroll position; true when it changed.
    pub(super) fn scrolled(&mut self, x: f64, y: f64) -> bool {
        if self.scroll == (x, y) {
            return false;
        }
        self.scroll = (x, y);
        true
    }

    /// The script of the main frame reported the link under the pointer, empty for none; true when it changed.
    pub(super) fn pointed(&mut self, link: &str) -> bool {
        if self.link == link {
            return false;
        }
        link.clone_into(&mut self.link);
        true
    }

    /// A navigation start with id; a new id starts a navigation and returns true, the id of the last one (a redirect) returns false.
    pub(super) fn started(&mut self, id: u64) -> bool {
        if self.navigation == Some(id) {
            return false;
        }
        self.navigation = Some(id);
        self.navigations += 1;
        self.loading = true;
        self.progress = 0.1;
        self.error = None;
        true
    }

    /// The content of the started navigation began to load.
    pub(super) fn content_loading(&mut self) {
        if self.loading {
            self.progress = 0.5;
        }
    }

    /// The completion of navigation id, with the web error status of a failure; only the last started navigation ends the load.
    pub(super) fn completed(&mut self, id: u64, failure: Option<i32>) -> bool {
        if self.navigation != Some(id) {
            return false;
        }
        self.loading = false;
        self.progress = 1.0;
        self.error = failure.map(|status| format!("navigation failed: web error status {status}"));
        true
    }

    /// The address of the document changed.
    pub(super) fn source(&mut self, url: &str) {
        url.clone_into(&mut self.url);
    }

    /// The title of the document changed, which is also the title of the current history entry.
    pub(super) fn titled(&mut self, title: &str) {
        title.clone_into(&mut self.title);
        if let Some(entry) = usize::try_from(self.index)
            .ok()
            .and_then(|index| self.entries.get_mut(index))
        {
            title.clone_into(&mut entry.1);
        }
    }

    /// The history changed to url with title, and whether the web view can go back and forward: a step back, a step forward, the
    /// current entry, or a new entry after the current one.
    pub(super) fn history(&mut self, url: &str, title: &str, back: bool, forward: bool) {
        if self.restored {
            self.visited(url, title);
            return;
        }
        self.can_go_back = back;
        self.can_go_forward = forward;
        let at = |index: i64| {
            usize::try_from(index)
                .ok()
                .and_then(|index| self.entries.get(index))
                .is_some_and(|entry| entry.0 == url)
        };
        if forward && at(self.index - 1) {
            self.index -= 1;
        } else if back && at(self.index + 1) {
            self.index += 1;
        } else if !at(self.index) {
            // default: an index of -1 (no entry) keeps no entry.
            let kept = usize::try_from(self.index + 1).unwrap_or(0);
            self.entries.truncate(kept);
            self.entries.push((url.to_string(), title.to_string()));
            self.index = self.entries.len() as i64 - 1;
        }
        if let Some(entry) = usize::try_from(self.index)
            .ok()
            .and_then(|index| self.entries.get_mut(index))
        {
            title.clone_into(&mut entry.1);
        }
    }

    /// The history event of url with title in a restored history, whose web view holds only the entries that it loaded itself: the
    /// address of the visited entry makes it current, the address of the current entry keeps it, and any other address drops the
    /// entries after the current one and appends itself; back and forward follow the kept entries.
    fn visited(&mut self, url: &str, title: &str) {
        let at = |entries: &[(String, String)], index: i64| {
            usize::try_from(index)
                .ok()
                .and_then(|index| entries.get(index))
                .is_some_and(|entry| entry.0 == url)
        };
        match self.visiting.take() {
            Some(target) if at(&self.entries, target as i64) => self.index = target as i64,
            _ if at(&self.entries, self.index) => {}
            _ => {
                // default: a restored history has a current entry, so the index is not -1.
                let kept = usize::try_from(self.index + 1).unwrap_or(0);
                self.entries.truncate(kept);
                self.entries.push((url.to_string(), String::new()));
                self.index = self.entries.len() as i64 - 1;
            }
        }
        if let Some(entry) = usize::try_from(self.index)
            .ok()
            .and_then(|index| self.entries.get_mut(index))
        {
            title.clone_into(&mut entry.1);
        }
        self.moves();
    }

    /// Sets back and forward of a restored history from its kept entries.
    fn moves(&mut self) {
        self.can_go_back = self.index > 0;
        self.can_go_forward = self.index + 1 < self.entries.len() as i64;
    }

    /// Restores the history of an interactionState into a state that has loaded nothing and returns the address of its current entry,
    /// which the region loads; the refusal leaves the state as it was (docs/spec/native-surfaces.md#document-regions-on-windows).
    pub(super) fn restore(&mut self, text: &str) -> Result<String, &'static str> {
        if self.navigations > 0 || self.index >= 0 {
            return Err(RESTORE_LOADED);
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(text)
            .ok()
            .filter(|bytes| !bytes.is_empty())
            .ok_or(RESTORE_NOT_BASE64)?;
        let (entries, index) = restored_history(&bytes).ok_or(RESTORE_REFUSED)?;
        let url = entries[index].0.clone();
        self.entries = entries;
        self.index = index as i64;
        self.restored = true;
        self.visiting = Some(index);
        self.moves();
        Ok(url)
    }

    /// Marks the entry target of a restored history as the one that the next history event makes current, and returns its address.
    pub(super) fn visit(&mut self, target: usize) -> Option<String> {
        let url = self.entries.get(target)?.0.clone();
        self.visiting = Some(target);
        Some(url)
    }

    /// The step that `go` runs for action (back 0, forward 1, reload 2, stop 3, entry 4) and offset, or none when the state does not
    /// allow it: back and forward as the web view can go, reload with an address, stop always, and an entry other than the current one
    /// inside the kept history.
    pub(super) fn step(&self, action: i32, offset: i32) -> Option<HistoryStep> {
        if self.restored && matches!(action, 0 | 1 | 4) {
            let target = match action {
                0 => self.index - 1,
                1 => self.index + 1,
                _ if offset == 0 => return None,
                _ => self.index + i64::from(offset),
            };
            return usize::try_from(target)
                .ok()
                .filter(|&target| target < self.entries.len())
                .map(HistoryStep::Visit);
        }
        match action {
            0 => self.can_go_back.then_some(HistoryStep::Back),
            1 => self.can_go_forward.then_some(HistoryStep::Forward),
            2 => (!self.url.is_empty()).then_some(HistoryStep::Reload),
            3 => Some(HistoryStep::Stop),
            4 => {
                let target = self.index + i64::from(offset);
                (offset != 0
                    && self.index >= 0
                    && target >= 0
                    && target < self.entries.len() as i64)
                    .then_some(HistoryStep::Entry(offset))
            }
            _ => None,
        }
    }

    /// The kept history as the JSON `{entries, index}` of the state.
    fn history_json(&self) -> serde_json::Value {
        let entries: Vec<_> = self
            .entries
            .iter()
            .map(|(url, title)| serde_json::json!({"url": url, "title": title}))
            .collect();
        serde_json::json!({"entries": entries, "index": self.index})
    }

    /// The interactionState: the base64 of the JSON of the kept history, and empty before its first entry, which a restore could not
    /// load (docs/spec/native-surfaces.md#document-regions-on-windows).
    pub(super) fn interaction_state(&self) -> String {
        if self.index < 0 {
            return String::new();
        }
        base64::engine::general_purpose::STANDARD.encode(self.history_json().to_string())
    }

    /// The state as the JSON of the other systems; scroll and link come from the script of the region.
    pub(super) fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "url": self.url, "title": self.title, "loading": self.loading, "progress": self.progress,
            "canGoBack": self.can_go_back, "canGoForward": self.can_go_forward, "error": self.error,
            "scroll": {"x": self.scroll.0, "y": self.scroll.1}, "history": self.history_json(),
            "link": self.link,
            "navigations": self.navigations,
        })
    }
}

/// A step of `go` (docs/spec/native-surfaces.md#document-regions-on-windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HistoryStep {
    Back,
    Forward,
    Reload,
    Stop,
    /// The entry at the offset from the current one, which the script of [HistoryStep::script] loads.
    Entry(i32),
    /// The entry at an index of a restored history, whose address the region navigates to.
    Visit(usize),
}

impl HistoryStep {
    /// The script that loads an entry: WebView2 has no call that loads an entry of its list.
    pub(super) fn script(self) -> String {
        match self {
            Self::Entry(offset) => format!("history.go({offset})"),
            _ => String::new(),
        }
    }
}

/// The entries and the index of the JSON `{entries, index}` of an interactionState: at least one entry, each with an address that
/// `load` takes and a title, and an index among them; none for another value.
fn restored_history(bytes: &[u8]) -> Option<(Vec<(String, String)>, usize)> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let entries = value
        .get("entries")?
        .as_array()?
        .iter()
        .map(|entry| {
            let url = entry.get("url")?.as_str()?;
            let title = entry.get("title")?.as_str()?;
            loads(url).then(|| (url.to_string(), title.to_string()))
        })
        .collect::<Option<Vec<_>>>()?;
    let index = usize::try_from(value.get("index")?.as_i64()?).ok()?;
    (index < entries.len()).then_some((entries, index))
}

/// The zoom factor of a value: a finite positive number, none for another value.
pub(super) fn zoom_factor(zoom: f64) -> Option<f64> {
    (zoom.is_finite() && zoom > 0.0).then_some(zoom)
}

/// The WebView2 environment of one data store directory: the environment once it arrived, or the regions that wait for it.
enum Environment {
    Waiting(Vec<Handle>),
    Ready(ICoreWebView2Environment),
}

thread_local! {
    /// The document regions that exist, by their window.
    static REGIONS: RefCell<HashMap<Handle, Rc<Region>>> = RefCell::default();
    /// The environment of each data store directory, which its regions share.
    static ENVIRONMENTS: RefCell<HashMap<String, Environment>> = RefCell::default();
}

fn hwnd(document: Handle) -> HWND {
    HWND(document as *mut _)
}

/// The region of document, or an error that names what for a handle that names no region, such as a region that was closed.
fn region_of(document: Handle, what: &str) -> Result<Rc<Region>, String> {
    REGIONS
        .with(|regions| regions.borrow().get(&document).cloned())
        .ok_or_else(|| format!("{what}: {document:#x} is no document region"))
}

/// Registers the class of the document windows once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| error("document region module", e))?;
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(document_procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(error(
                    "document region class",
                    ::windows::core::Error::from_thread(),
                ));
            }
            Ok(())
        })
        .clone()
}

/// The window procedure of a document window: the controller covers the client area at each size, and the destruction of the window,
/// by its close or with its surface host, closes the controller and forgets the region.
unsafe extern "system" fn document_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_SIZE => {
            if let Ok(region) = region_of(window.0 as Handle, "document bounds")
                && let Err(failure) = fit(window, &region)
                    .and_then(|()| background::refresh(window.0 as Handle, &region))
            {
                log_error("document region", failure);
            }
            #[cfg(feature = "diagnostics")]
            if let Err(failure) = marker::raise(window) {
                log_error("document region", failure);
            }
        }
        WM_NCDESTROY => {
            let region = REGIONS.with(|regions| regions.borrow_mut().remove(&(window.0 as Handle)));
            let controller = match region {
                Some(region) => region.controller.borrow_mut().take(),
                None => None,
            };
            if let Some(controller) = controller
                && let Err(failure) = unsafe { controller.Close() }
            {
                log_error(
                    "document region",
                    error("document controller close", failure),
                );
            }
        }
        _ => {}
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Sets the bounds of the controller of region to the client area of its window.
fn fit(window: HWND, region: &Region) -> Result<(), String> {
    let Some(controller) = region.controller.borrow().clone() else {
        return Ok(());
    };
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) }.map_err(|e| error("document client area", e))?;
    unsafe { controller.SetBounds(client) }.map_err(|e| error("document bounds", e))
}

/// The state of a region that reports error before any document: the state before the first load with its error.
pub(super) fn failed_state(failure: &str) -> String {
    let mut state = DocumentState::new();
    state.error = Some(failure.to_string());
    state.json().to_string()
}

/// Reports failure as the error of the state of document, when the region still exists.
fn report_failure(document: Handle, failure: String) {
    if let Ok(region) = region_of(document, "document creation") {
        let changed = region.changed.clone();
        changed(failed_state(&failure));
    }
}

/// Creates a hidden document region in the surface host surface, whose WebView2 arrives in a later turn in the environment of the data
/// store directory of options. A view (options with a channel) is not made on Windows yet.
pub fn create_document(
    surface: Handle,
    options: DocumentOptions<'_>,
    changed: Box<dyn Fn(String)>,
) -> Result<Handle, String> {
    if options.channel.is_some() {
        return Err("document view: a view is not implemented on windows".into());
    }
    let host = super::surface::host_window(surface, "document region")?;
    register_class()?;
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map_err(|e| error("document region module", e))?;
    let created = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            PCWSTR::null(),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(host),
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(|e| error("document region creation", e))?;
    let document = created.0 as Handle;
    REGIONS.with(|regions| {
        regions.borrow_mut().insert(
            document,
            Rc::new(Region {
                controller: RefCell::default(),
                pending: RefCell::default(),
                zoom: Cell::default(),
                dark: Cell::default(),
                blurred: Cell::default(),
                stilled: Cell::default(),
                capture: Cell::default(),
                state: RefCell::new(DocumentState::new()),
                changed: changed.into(),
                plugin: options.plugin.to_string(),
                folder: options.folder.to_string(),
                view: options.channel.is_some(),
                opened: Cell::default(),
                channel: RefCell::default(),
                world: RefCell::default(),
                receivers: channel::Receivers::default(),
                binaries: RefCell::default(),
            }),
        );
    });
    if let Err(failure) = ask_controller(options.directory, document) {
        report_failure(document, failure);
    }
    Ok(document)
}

/// Asks for the controller of document in the environment of directory, which is created at the first region of the directory.
fn ask_controller(directory: &str, document: Handle) -> Result<(), String> {
    let ready = ENVIRONMENTS.with(|environments| {
        let mut environments = environments.borrow_mut();
        match environments.get_mut(directory) {
            Some(Environment::Ready(environment)) => Some(Some(environment.clone())),
            Some(Environment::Waiting(waiting)) => {
                waiting.push(document);
                Some(None)
            }
            None => {
                environments.insert(directory.to_string(), Environment::Waiting(vec![document]));
                None
            }
        }
    });
    match ready {
        Some(Some(environment)) => create_controller(&environment, document),
        Some(None) => Ok(()),
        None => create_environment(directory),
    }
}

/// Creates the environment of directory and hands it to the regions that wait for it; a failure fails each of them.
fn create_environment(directory: &str) -> Result<(), String> {
    let key = directory.to_string();
    let arrived = key.clone();
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |result, environment| {
            let waiting = ENVIRONMENTS.with(|environments| {
                let mut environments = environments.borrow_mut();
                let waiting = match environments.remove(&arrived) {
                    Some(Environment::Waiting(waiting)) => waiting,
                    _ => Vec::new(),
                };
                if let (Ok(()), Some(environment)) = (&result, &environment) {
                    environments.insert(arrived.clone(), Environment::Ready(environment.clone()));
                }
                waiting
            });
            let ready = match (result, environment) {
                (Ok(()), Some(environment)) => Ok(environment),
                (Ok(()), None) => {
                    Err("document environment: WebView2 gave no environment".to_string())
                }
                (Err(failure), _) => Err(error("document environment", failure)),
            };
            for document in waiting {
                let made = ready
                    .as_ref()
                    .map_err(Clone::clone)
                    .and_then(|environment| create_controller(environment, document));
                if let Err(failure) = made {
                    report_failure(document, failure);
                }
            }
            Ok(())
        },
    ));
    let folder = HSTRING::from(directory);
    let options = ICoreWebView2EnvironmentOptions::from(scheme::environment_options());
    let asked = unsafe {
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &options, &handler)
    };
    if let Err(failure) = asked {
        ENVIRONMENTS.with(|environments| environments.borrow_mut().remove(&key));
        return Err(error("document environment", failure));
    }
    Ok(())
}

/// Creates the controller of document in environment. A controller that arrives for a region that was closed is closed at once.
fn create_controller(
    environment: &ICoreWebView2Environment,
    document: Handle,
) -> Result<(), String> {
    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            let controller = match (result, controller) {
                (Ok(()), Some(controller)) => controller,
                (Ok(()), None) => {
                    report_failure(
                        document,
                        "document controller: WebView2 gave no controller".into(),
                    );
                    return Ok(());
                }
                (Err(failure), _) => {
                    report_failure(document, error("document controller", failure));
                    return Ok(());
                }
            };
            let Ok(region) = region_of(document, "document controller") else {
                // The region closed before its controller arrived.
                unsafe { controller.Close() }?;
                return Ok(());
            };
            if let Err(failure) = adopt(document, &region, controller) {
                report_failure(document, failure);
            }
            Ok(())
        },
    ));
    unsafe { environment.CreateCoreWebView2Controller(hwnd(document), &handler) }
        .map_err(|e| error("document controller", e))
}

/// Keeps the arrived controller of region: it covers the window, is visible while the window is, and loads the address that waits.
fn adopt(
    document: Handle,
    region: &Region,
    controller: ICoreWebView2Controller,
) -> Result<(), String> {
    show_web_view(document, region, &controller)?;
    let core = unsafe { controller.CoreWebView2() }.map_err(|e| error("document web view", e))?;
    if let Some(zoom) = region.zoom.get() {
        unsafe { controller.SetZoomFactor(zoom) }.map_err(|e| error("document zoom", e))?;
    }
    if let Some(dark) = region.dark.get() {
        apply_scheme(&core, dark)?;
    }
    *region.controller.borrow_mut() = Some(controller);
    watch(document, &core)?;
    scheme::serve(document, &core)?;
    fit(hwnd(document), region)?;
    background::capture(document, region)?;
    channel::open_world(document, &core, move || {
        let Ok(region) = region_of(document, "document script") else {
            return;
        };
        region.opened.set(true);
        let pending = region.pending.borrow_mut().take();
        if let Some(url) = pending
            && let Err(failure) = navigate(&region, &url)
        {
            report_failure(document, failure);
        }
    })
}

/// Applies change to the state of document and reports the state when change returns true; a region that was closed reports nothing.
fn report(document: Handle, change: impl FnOnce(&mut DocumentState) -> bool) {
    let Ok(region) = region_of(document, "document state") else {
        return;
    };
    let state = {
        let mut state = region.state.borrow_mut();
        if !change(&mut state) {
            return;
        }
        state.json().to_string()
    };
    let changed = region.changed.clone();
    changed(state);
}

/// Reads a string property of WebView2 through read, which hands out a string that the caller frees.
fn read_text(
    read: impl FnOnce(*mut PWSTR) -> ::windows::core::Result<()>,
) -> ::windows::core::Result<String> {
    let mut text = PWSTR::null();
    read(&mut text)?;
    Ok(take_pwstr(text))
}

/// Reads a flag of WebView2 through read.
fn read_flag(
    read: impl FnOnce(*mut BOOL) -> ::windows::core::Result<()>,
) -> ::windows::core::Result<bool> {
    let mut flag = BOOL::default();
    read(&mut flag)?;
    Ok(flag.as_bool())
}

/// Subscribes the state of document to the navigation events of core, which WebView2 raises on the UI thread. The close of the
/// controller ends the subscriptions.
fn watch(document: Handle, core: &ICoreWebView2) -> Result<(), String> {
    let mut token = 0i64;
    let starting = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let mut id = 0u64;
            unsafe { args.NavigationId(&mut id) }?;
            report(document, |state| state.started(id));
        }
        Ok(())
    }));
    unsafe { core.add_NavigationStarting(&starting, &mut token) }
        .map_err(|e| error("document navigation start", e))?;
    let content = ContentLoadingEventHandler::create(Box::new(move |_, _| {
        report(document, |state| {
            state.content_loading();
            true
        });
        channel::change(document, channel::Channel::committed);
        Ok(())
    }));
    unsafe { core.add_ContentLoading(&content, &mut token) }
        .map_err(|e| error("document content loading", e))?;
    let completed = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let mut id = 0u64;
            unsafe { args.NavigationId(&mut id) }?;
            let success = read_flag(|flag| unsafe { args.IsSuccess(flag) })?;
            let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            unsafe { args.WebErrorStatus(&mut status) }?;
            let failure = (!success).then_some(status.0);
            report(document, |state| state.completed(id, failure));
        }
        Ok(())
    }));
    unsafe { core.add_NavigationCompleted(&completed, &mut token) }
        .map_err(|e| error("document navigation completion", e))?;
    let source = SourceChangedEventHandler::create(Box::new(move |sender, _| {
        if let Some(sender) = sender {
            let url = read_text(|text| unsafe { sender.Source(text) })?;
            report(document, |state| {
                state.source(&url);
                true
            });
        }
        Ok(())
    }));
    unsafe { core.add_SourceChanged(&source, &mut token) }
        .map_err(|e| error("document source", e))?;
    let title = DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
        if let Some(sender) = sender {
            let title = read_text(|text| unsafe { sender.DocumentTitle(text) })?;
            report(document, |state| {
                state.titled(&title);
                true
            });
        }
        Ok(())
    }));
    unsafe { core.add_DocumentTitleChanged(&title, &mut token) }
        .map_err(|e| error("document title", e))?;
    let history = HistoryChangedEventHandler::create(Box::new(move |sender, _| {
        if let Some(sender) = sender {
            let url = read_text(|text| unsafe { sender.Source(text) })?;
            let title = read_text(|text| unsafe { sender.DocumentTitle(text) })?;
            let back = read_flag(|flag| unsafe { sender.CanGoBack(flag) })?;
            let forward = read_flag(|flag| unsafe { sender.CanGoForward(flag) })?;
            report(document, |state| {
                state.history(&url, &title, back, forward);
                true
            });
        }
        Ok(())
    }));
    unsafe { core.add_HistoryChanged(&history, &mut token) }
        .map_err(|e| error("document history", e))
}

/// Navigates the controller of region to url, or keeps url until the controller arrived and the world of its script exists.
fn navigate(region: &Region, url: &str) -> Result<(), String> {
    let controller = region.controller.borrow().clone();
    let Some(controller) = controller.filter(|_| region.opened.get()) else {
        *region.pending.borrow_mut() = Some(url.to_string());
        return Ok(());
    };
    let core = unsafe { controller.CoreWebView2() }.map_err(|e| error("document web view", e))?;
    unsafe { core.Navigate(&HSTRING::from(url)) }.map_err(|e| error("document navigation", e))
}

/// The scheme of url in lower case, none for a text without a scheme.
fn scheme_of(url: &str) -> Option<String> {
    let (scheme, _) = url.split_once(':')?;
    let mut characters = scheme.chars();
    let first = characters.next()?;
    (first.is_ascii_alphabetic()
        && characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
    .then(|| scheme.to_ascii_lowercase())
}

/// Whether url is an http, https, file or soksak address, which a region loads.
fn loads(url: &str) -> bool {
    matches!(
        scheme_of(url).as_deref(),
        Some("http" | "https" | "file" | scheme::SCHEME)
    )
}

/// Loads an http, https, file or soksak address in document and returns true; another scheme returns false.
pub fn load_document(document: Handle, url: &str) -> Result<bool, String> {
    let region = region_of(document, "document navigation")?;
    if !loads(url) {
        return Ok(false);
    }
    navigate(&region, url).map(|()| true)
}

/// Places document at its CSS pixel insets from the edges of the client area of its surface host, each edge rounded to the nearest
/// pixel, and shows it when visible and it has an area; the controller is visible with it.
pub fn place_document(document: Handle, insets: Insets, visible: bool) -> Result<(), String> {
    let region = region_of(document, "document placement")?;
    let window = hwnd(document);
    let host = unsafe { GetParent(window) }.map_err(|e| error("document surface host", e))?;
    let mut client = RECT::default();
    unsafe { GetClientRect(host, &mut client) }.map_err(|e| error("document host area", e))?;
    let dpi = unsafe { GetDpiForWindow(window) };
    if dpi == 0 {
        return Err(format!(
            "document placement: the region {document:#x} has no DPI"
        ));
    }
    let scale = f64::from(dpi) / 96.0;
    let left = (insets.left * scale).round() as i32;
    let top = (insets.top * scale).round() as i32;
    let right = client.right - (insets.right * scale).round() as i32;
    let bottom = client.bottom - (insets.bottom * scale).round() as i32;
    let shown = visible && right > left && bottom > top;
    unsafe {
        SetWindowPos(
            window,
            None,
            left,
            top,
            (right - left).max(0),
            (bottom - top).max(0),
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| error("document placement", e))?;
    let _was_shown = unsafe { ShowWindow(window, if shown { SW_SHOWNA } else { SW_HIDE }) };
    let controller = region.controller.borrow().clone();
    match controller {
        Some(controller) => show_web_view(document, &region, &controller),
        None => Ok(()),
    }
}

/// Whether the web view of region, the region of document, shows: while its window is shown and no still covers it. The browser window
/// of a windowed WebView2 is a child that this host does not create, and a sibling above it covers it only when that child clips its
/// siblings (`WS_CLIPSIBLINGS`), which WebView2 does not promise; a web view with `IsVisible` FALSE is not rendered, so hiding it leaves
/// the still the only painter of the region.
fn shown_with(document: Handle, region: &Region) -> bool {
    let visible =
        unsafe { ::windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(hwnd(document)) }
            .as_bool();
    visible && !region.stilled.get()
}

/// Whether the web view of document shows (`shown_with`); false for a handle that names no region.
pub(super) fn web_view_shown(document: Handle) -> bool {
    region_of(document, "document visibility").is_ok_and(|region| shown_with(document, &region))
}

/// Sets the visibility of controller, the controller of region, the region of document, to `shown_with`.
pub(super) fn show_web_view(
    document: Handle,
    region: &Region,
    controller: &ICoreWebView2Controller,
) -> Result<(), String> {
    let shown = shown_with(document, region);
    unsafe { controller.SetIsVisible(shown) }.map_err(|e| error("document visibility", e))
}

/// The web view of the controller of region, none before the controller arrives.
fn core_of(region: &Region) -> Result<Option<ICoreWebView2>, String> {
    let Some(controller) = region.controller.borrow().clone() else {
        return Ok(None);
    };
    unsafe { controller.CoreWebView2() }
        .map(Some)
        .map_err(|e| error("document web view", e))
}

/// Runs the step of `go` that the state of document allows for action and offset, and returns whether it ran; a region whose
/// controller has not arrived has loaded nothing, so its state allows only stop, which then has nothing to stop.
pub fn go_document(document: Handle, action: i32, offset: i32) -> Result<bool, String> {
    let region = region_of(document, "document history")?;
    let Some(step) = region.state.borrow().step(action, offset) else {
        return Ok(false);
    };
    let Some(core) = core_of(&region)? else {
        return Ok(step == HistoryStep::Stop);
    };
    let ran = match step {
        HistoryStep::Back => unsafe { core.GoBack() },
        HistoryStep::Forward => unsafe { core.GoForward() },
        HistoryStep::Reload => unsafe { core.Reload() },
        HistoryStep::Stop => unsafe { core.Stop() },
        HistoryStep::Entry(_) => {
            let handler = ExecuteScriptCompletedHandler::create(Box::new(|result, _| {
                if let Err(failure) = result {
                    log_error("document region", error("document history entry", failure));
                }
                Ok(())
            }));
            unsafe { core.ExecuteScript(&HSTRING::from(step.script()), &handler) }
        }
        HistoryStep::Visit(target) => {
            let Some(url) = region.state.borrow_mut().visit(target) else {
                return Ok(false);
            };
            unsafe { core.Navigate(&HSTRING::from(url)) }
        }
    };
    ran.map(|()| true).map_err(|e| error("document history", e))
}

/// Sets the zoom factor of document and returns true, or returns false for a factor that is not finite and positive; a region whose
/// controller has not arrived applies it when the controller arrives.
pub fn zoom_document(document: Handle, zoom: f64) -> Result<bool, String> {
    let region = region_of(document, "document zoom")?;
    let Some(zoom) = zoom_factor(zoom) else {
        return Ok(false);
    };
    region.zoom.set(Some(zoom));
    if let Some(controller) = region.controller.borrow().clone() {
        unsafe { controller.SetZoomFactor(zoom) }.map_err(|e| error("document zoom", e))?;
        background::capture(document, &region)?;
    }
    Ok(true)
}

/// Sets the preferred color scheme of the profile of core to dark or light.
fn apply_scheme(core: &ICoreWebView2, dark: bool) -> Result<(), String> {
    let profile = unsafe {
        core.cast::<ICoreWebView2_13>()
            .and_then(|core| core.Profile())
    }
    .map_err(|e| error("document profile", e))?;
    let scheme = if dark {
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
    } else {
        COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
    };
    unsafe { profile.SetPreferredColorScheme(scheme) }
        .map_err(|e| error("document color scheme", e))
}

/// Sets the dark or light appearance of document through the color scheme of its profile; a region whose controller has not arrived
/// applies it when the controller arrives.
pub fn set_document_appearance(document: Handle, dark: bool) -> Result<(), String> {
    let region = region_of(document, "document appearance")?;
    region.dark.set(Some(dark));
    match core_of(&region)? {
        Some(core) => apply_scheme(&core, dark),
        None => Ok(()),
    }
}

/// The interactionState of document (`DocumentState::interaction_state`), or none for a handle that names no region, such as a closed
/// one.
pub fn document_interaction_state(document: Handle) -> Result<Option<String>, String> {
    let region = REGIONS.with(|regions| regions.borrow().get(&document).cloned());
    Ok(region.map(|region| region.state.borrow().interaction_state()))
}

/// Restores the interactionState into document, which has loaded nothing, reports the restored state and loads the address of its
/// current entry, also when the controller arrives later; the error is the refusal of the restore
/// (docs/spec/native-surfaces.md#document-regions-on-windows).
pub fn restore_document(document: Handle, state: &str) -> Result<(), String> {
    let Some(region) = REGIONS.with(|regions| regions.borrow().get(&document).cloned()) else {
        return Err("the document region is closed".into());
    };
    if region.pending.borrow().is_some() {
        return Err(RESTORE_LOADED.into());
    }
    let (url, restored) = {
        let mut kept = region.state.borrow_mut();
        let url = kept.restore(state).map_err(str::to_string)?;
        (url, kept.json().to_string())
    };
    let changed = region.changed.clone();
    changed(restored);
    navigate(&region, &url)
}

/// Makes the document regions of window draw while the window is covered, or ends that. The environments of the regions of a
/// diagnostic build already turn off the native window occlusion of Chromium for every region, which no call can change for one window
/// (docs/spec/native-surfaces.md#document-regions-on-windows), so the call checks only its window.
#[cfg(feature = "diagnostics")]
pub fn draw_documents_covered(window: Handle, _draw: bool) -> Result<(), String> {
    if !unsafe { ::windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(hwnd(window))) }.as_bool()
    {
        return Err("the covered drawing names no window".into());
    }
    Ok(())
}

/// Closes document: the destruction of its window closes its controller and forgets it.
pub fn close_document(document: Handle) -> Result<(), String> {
    region_of(document, "document removal")?;
    unsafe { DestroyWindow(hwnd(document)) }.map_err(|e| error("document removal", e))
}

#[path = "document_background.rs"]
mod background;
pub use background::set_document_background;

#[path = "document_channel.rs"]
mod channel;

#[path = "document_scheme.rs"]
mod scheme;

#[path = "document_binary.rs"]
mod binary;
pub use binary::{put_document_binary, take_document_binary};

#[cfg(feature = "diagnostics")]
#[path = "document_marker.rs"]
mod marker;
pub use channel::{
    ack_document_stream, box_document, post_document, query_document, set_document_event,
    set_document_message, set_document_stream, set_document_stream_on,
};
#[cfg(feature = "diagnostics")]
pub use marker::document_viewport_marker;

#[cfg(test)]
#[path = "document_test.rs"]
mod tests;
