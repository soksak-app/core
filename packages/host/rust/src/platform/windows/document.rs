//! The core root and the view import map of the views (docs/spec/plugin-processes.md, rule 4), and the addresses of the web views
//! of the regions and the views (docs/spec/native-host.md#application-addresses). The application sets the core root and the map at
//! its start. The core root answers only the requests of a view, with the plugin of its view configuration, and the import map goes
//! into the page of a view; the platform stores both for the resource request handler of the WebView2 of a view.
//!
//! WebView2 refuses a cross-origin request of a scheme other than http and https, so a web view takes each address
//! soksak://<owner>/<path> that the host names at http://soksak.<owner>.localhost/<path>, which keeps one origin for each owner on a
//! loopback name.
//!
//! The document regions and the views of Windows (docs/spec/native-surfaces.md#document-regions-on-windows): each is a WebView2 with
//! windowed hosting whose parent window is its surface host, in the WebView2 environment of its data store directory. Call every
//! function of a region on the UI thread, which owns the surface hosts and the objects of WebView2.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{LazyLock, Mutex, OnceLock, PoisonError};

use ::windows::Win32::Foundation::{HWND, RECT, RPC_E_CHANGED_MODE};
use ::windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, IStream,
};
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::Shell::{SHCreateMemStream, SHCreateStreamOnFileEx};
use ::windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use ::windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR};
use sha2::{Digest, Sha256};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    COREWEBVIEW2_WEB_ERROR_STATUS, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2_8, ICoreWebView2_11,
    ICoreWebView2_13, ICoreWebView2Controller, ICoreWebView2DevToolsProtocolEventReceivedEventArgs,
    ICoreWebView2DevToolsProtocolEventReceiver, ICoreWebView2Environment,
    ICoreWebView2NavigationCompletedEventArgs, ICoreWebView2NavigationStartingEventArgs,
    ICoreWebView2WebResourceRequestedEventArgs,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, ContentLoadingEventHandler,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DevToolsProtocolEventReceivedEventHandler, DocumentTitleChangedEventHandler,
    HistoryChangedEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    SourceChangedEventHandler, WebResourceRequestedEventHandler,
};

use super::super::{CoreRootResolver, DocumentOptions, Handle, Insets};
use super::application_log::{log_error, log_info};

/// The resolver of the core root. The application sets one at its start, and it stays for the process.
static CORE_ROOT: OnceLock<CoreRootResolver> = OnceLock::new();
/// The view import map of the application, with each specifier at the address that a web view takes for it.
static VIEW_IMPORT_MAP: Mutex<Option<String>> = Mutex::new(None);

/// The scheme of the addresses that the host names.
const SOKSAK_SCHEME: &str = "soksak://";
/// The scheme, the start and the end of the host at which a web view takes them.
const LOCAL_HOST_SCHEME: &str = "http://";
const LOCAL_HOST_START: &str = "soksak.";
const LOCAL_HOST_END: &str = ".localhost";

/// Registers the resolver of the core root; a second registration is refused.
pub fn set_core_root(resolve: CoreRootResolver) -> Result<(), String> {
    CORE_ROOT
        .set(resolve)
        .map_err(|_| "the core root resolver is already set".to_string())
}

/// The form of the view import map: a JSON object whose imports map each specifier to an address.
#[derive(serde::Deserialize, serde::Serialize)]
struct ImportMap {
    imports: BTreeMap<String, String>,
}

/// Sets the view import map that the page of each view receives, with each specifier at the address that a web view takes for it.
pub fn set_view_import_map(map: &str) -> Result<(), String> {
    let refused = || "the view import map is not a JSON object of string imports".to_string();
    let mut read: ImportMap = serde_json::from_str(map).map_err(|_| refused())?;
    for address in read.imports.values_mut() {
        *address = web_address(address);
    }
    let given = serde_json::to_string(&read).map_err(|err| err.to_string())?;
    *VIEW_IMPORT_MAP
        .lock()
        // default: a lock that a panicking thread poisoned still holds the map, which this call replaces; the panic hook records
        // the panic.
        .unwrap_or_else(PoisonError::into_inner) = Some(given);
    Ok(())
}

/// The address that a web view takes for address: http://soksak.<owner>.localhost/<path> for soksak://<owner>/<path>, with its
/// path, its query and its fragment unchanged, and every other address unchanged.
pub fn web_address(address: &str) -> String {
    let Some(rest) = address.strip_prefix(SOKSAK_SCHEME) else {
        return address.to_string();
    };
    // default: an address with no path, query or fragment holds its host up to its end.
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (owner, tail) = rest.split_at(end);
    let slash = if tail.starts_with('/') { "" } else { "/" };
    format!("{LOCAL_HOST_SCHEME}{LOCAL_HOST_START}{owner}{LOCAL_HOST_END}{slash}{tail}")
}

/// The owner and the path of a request of a web view at http://soksak.<owner>.localhost/<path>, without its query and its
/// fragment. A request of another scheme or another host names no owner and gives two empty texts.
pub fn owner_of_request(address: &str) -> (String, String) {
    let none = || (String::new(), String::new());
    let Some(rest) = address.strip_prefix(LOCAL_HOST_SCHEME) else {
        return none();
    };
    // default: an address with no path, query or fragment holds its host up to its end.
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(end);
    let Some(owner) = host
        .strip_prefix(LOCAL_HOST_START)
        .and_then(|name| name.strip_suffix(LOCAL_HOST_END))
        .filter(|owner| !owner.is_empty())
    else {
        return none();
    };
    // default: a tail with no query or fragment is its path whole.
    let path = &tail[..tail.find(['?', '#']).unwrap_or(tail.len())];
    let path = if path.is_empty() { "/" } else { path };
    (owner.to_string(), path.to_string())
}

/// The names of each COREWEBVIEW2_WEB_ERROR_STATUS by its value.
const WEB_ERROR_STATUS_NAMES: [&str; 19] = [
    "unknown",
    "certificate common name is incorrect",
    "certificate expired",
    "client certificate contains errors",
    "certificate revoked",
    "certificate is invalid",
    "server unreachable",
    "timeout",
    "invalid server response",
    "connection aborted",
    "connection reset",
    "disconnected",
    "cannot connect",
    "host name not resolved",
    "operation canceled",
    "redirect failed",
    "unexpected error",
    "valid authentication credentials required",
    "valid proxy authentication required",
];

/// COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED, the status of a navigation that a later one replaced, which is no failure of
/// the region.
const WEB_ERROR_STATUS_OPERATION_CANCELED: i32 = 14;

/// The name of the isolated world of the script of a region, and the name of the binding through which that script reports the form
/// flag of its frame document, the press of the left button, the scroll position and the link under the pointer.
const REGION_WORLD: &str = "soksak-region";
const REGION_BINDING: &str = "soksakRegion";

/// The script of a region in its isolated world of each frame document. In every frame it generates an identifier for its frame
/// document and reports the form flag: set at the first trusted input event on a form field or a contenteditable element, and
/// cleared at a form submit and at pagehide. The identifier comes from crypto.getRandomValues, because crypto.randomUUID exists only
/// in a secure context and a region loads http addresses too. In every frame it reports a trusted pointerdown of the primary
/// button, the press of the left button on the region. In the main frame it reports the scroll position of the document at each
/// scroll event, which the document of a hidden region also receives, and the address of the link under the pointer at mouseover
/// and mouseout.
const REGION_SCRIPT: &str = r#"(() => {
  const report = (value) => globalThis.soksakRegion(JSON.stringify(value));
  const frame = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");
  let edited = false;
  addEventListener("input", (event) => {
    if (edited || !event.isTrusted) return;
    const target = event.composedPath()[0];
    if (!(target instanceof Element) || !(target.matches("input, textarea, select") || target.isContentEditable)) return;
    edited = true;
    report({ form: { frame, edited: true } });
  }, true);
  const clear = () => {
    if (!edited) return;
    edited = false;
    report({ form: { frame, edited: false } });
  };
  addEventListener("submit", clear, true);
  addEventListener("pagehide", clear);
  addEventListener("pointerdown", (event) => {
    if (event.isTrusted && event.button === 0) report({ press: true });
  }, true);
  if (window.top !== window) return;
  addEventListener("scroll", () => report({ scroll: { x: window.scrollX, y: window.scrollY } }), { passive: true, capture: true });
  const linkOf = (target) => target instanceof Element ? target.closest("a[href]") : null;
  addEventListener("mouseover", (event) => {
    const link = linkOf(event.target);
    report({ link: link ? link.href : "" });
  }, true);
  addEventListener("mouseout", (event) => {
    if (!linkOf(event.relatedTarget)) report({ link: "" });
  }, true);
})();"#;

/// One entry of the session history of a region.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct RegionEntry {
    url: String,
    title: String,
}

/// The session history of a region: its entries from the oldest to the newest and the index of the current entry, -1 before the
/// first load. ids are the entry ids of the DevTools Protocol, in the order of the entries.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct RegionHistory {
    entries: Vec<RegionEntry>,
    index: i64,
    #[serde(skip)]
    ids: Vec<i64>,
}

/// The scroll position of the document of a region in CSS pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct RegionScroll {
    x: f64,
    y: f64,
}

/// The state that a region sends, the document-state of docs/spec/native-surfaces.md#document-regions.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegionState {
    url: String,
    title: String,
    loading: bool,
    progress: f64,
    can_go_back: bool,
    can_go_forward: bool,
    error: Option<String>,
    scroll: RegionScroll,
    history: RegionHistory,
    link: String,
    navigations: u64,
}

/// The placement of a region: the insets of its surface in CSS pixels, whether it shows, and whether the host placed it.
#[derive(Clone, Copy, Default)]
struct RegionFrame {
    insets: Insets,
    visible: bool,
    placed: bool,
}

/// The options of a region, which it keeps for its life.
struct RegionOptions {
    folder: String,
    plugin: String,
    channel: Option<String>,
}

/// An event subscription of the web view of a region, which the close ends with its token.
#[derive(Clone, Copy)]
enum RegionEvent {
    NavigationStarting,
    ContentLoading,
    SourceChanged,
    DocumentTitleChanged,
    HistoryChanged,
    NavigationCompleted,
    WebResourceRequested,
}

/// The reply of a box query of a region, which the region answers once.
type BoxReply = Box<dyn FnOnce(String) + Send>;

/// The changing part of a region, which belongs to the UI thread.
#[derive(Default)]
struct RegionInner {
    /// The environment of the region, which creates the responses to its requests.
    environment: Option<ICoreWebView2Environment>,
    /// The decoded path of the last load of a view, the page that receives the view import map.
    view_page: String,
    /// The controller and the web view of the region, none until WebView2 created them.
    controller: Option<ICoreWebView2Controller>,
    core: Option<ICoreWebView2>,
    /// Whether the region was closed, and whether the script of the region was added, after which the region navigates.
    closed: bool,
    ready: bool,
    /// The placement, the address, the zoom and the appearance that the host set, which the controller takes when it comes.
    frame: RegionFrame,
    address: String,
    zoom: f64,
    dark: Option<bool>,
    /// The state that the region sends.
    state: Option<RegionState>,
    /// The address of the main frame navigation that started and has not completed.
    navigating: String,
    /// Whether the main frame committed a document, and the identifiers of the frame documents that hold a form flag.
    committed: bool,
    forms: HashSet<String>,
    /// The receiver of the events of the region, none until the host sets it.
    event: Option<Rc<dyn Fn(String)>>,
    /// The reply of each box query that has not answered, by its number, which the close answers as closed.
    box_replies: BTreeMap<u64, BoxReply>,
    box_count: u64,
    /// The event subscriptions of the web view and the DevTools event receivers with their tokens, which the close ends.
    events: Vec<(RegionEvent, i64)>,
    receivers: Vec<(ICoreWebView2DevToolsProtocolEventReceiver, i64)>,
}

/// A document region or a view.
struct Region {
    host: HWND,
    options: RegionOptions,
    changed: Box<dyn Fn(String)>,
    inner: RefCell<RegionInner>,
}

/// A region that waits for the environment of its data store directory.
type EnvironmentWait = Box<dyn FnOnce(Result<ICoreWebView2Environment, String>)>;

/// The WebView2 environment of one data store directory: the environment, none while its creation runs, the failure of the creation,
/// and the regions that wait for it.
#[derive(Default)]
struct RegionEnvironment {
    environment: Option<ICoreWebView2Environment>,
    failure: Option<String>,
    waiting: Vec<EnvironmentWait>,
}

thread_local! {
    /// The regions that exist, by their handle.
    static REGIONS: RefCell<HashMap<Handle, Rc<Region>>> = RefCell::default();
    /// The environments of the data store directories, which the process keeps.
    static ENVIRONMENTS: RefCell<HashMap<String, RegionEnvironment>> = RefCell::default();
}

/// The region of document, or none for a handle that names no region, such as a closed one.
fn region_of(document: Handle) -> Option<Rc<Region>> {
    REGIONS.with(|regions| regions.borrow().get(&document).cloned())
}

/// Writes the failure of an operation of a region without an error result to the application log.
fn report_region(failure: impl std::fmt::Display) {
    log_error("document region", failure);
}

/// Names the failure of a call of WebView2 with its HRESULT.
fn result_error(name: &str, failure: &::windows::core::Error) -> String {
    format!("{name}: HRESULT {:#010x}", failure.code().0 as u32)
}

/// Reads a text that WebView2 allocates and frees it.
fn read_text(
    name: &str,
    read: impl FnOnce(*mut PWSTR) -> ::windows::core::Result<()>,
) -> Result<String, String> {
    let mut text = PWSTR::null();
    read(&mut text).map_err(|e| result_error(name, &e))?;
    // SAFETY: WebView2 answered a text that ends with NUL, or null.
    let value = if text.is_null() {
        Ok(String::new())
    } else {
        unsafe { text.to_string() }
    };
    // SAFETY: WebView2 allocated the text with CoTaskMemAlloc.
    unsafe { CoTaskMemFree(Some(text.0.cast_const().cast())) };
    value.map_err(|e| format!("{name}: the text is not UTF-16: {e}"))
}

/// Runs ready with the environment of directory, at once when it exists and otherwise when its creation ends.
fn with_environment(directory: &str, ready: EnvironmentWait) -> Result<(), String> {
    let mut ready = Some(ready);
    let known = ENVIRONMENTS.with(|environments| {
        let mut environments = environments.borrow_mut();
        let entry = environments.get_mut(directory)?;
        if let Some(environment) = &entry.environment {
            return Some(Some(Ok(environment.clone())));
        }
        if let Some(failure) = &entry.failure {
            return Some(Some(Err(failure.clone())));
        }
        entry.waiting.extend(ready.take());
        Some(None)
    });
    match (known, ready.take()) {
        (Some(Some(result)), Some(ready)) => {
            ready(result);
            return Ok(());
        }
        (Some(_), _) => return Ok(()),
        (None, Some(ready_now)) => ready = Some(ready_now),
        (None, None) => {}
    }
    let ready = ready.ok_or("the region that waits for the environment is gone")?;
    // WebView2 runs in the single-threaded apartment of the UI thread, as a framework initializes COM on it; a thread that holds that
    // apartment already answers S_FALSE, which is a success. A thread in the multithreaded apartment answers RPC_E_CHANGED_MODE, and
    // WebView2 runs in no such thread.
    let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if started == RPC_E_CHANGED_MODE {
        return Err(
            "the COM apartment of the UI thread: the thread is in the multithreaded apartment"
                .into(),
        );
    }
    started
        .ok()
        .map_err(|e| format!("the COM apartment of the UI thread: {e}"))?;
    ENVIRONMENTS.with(|environments| {
        environments.borrow_mut().insert(
            directory.to_string(),
            RegionEnvironment {
                waiting: vec![ready],
                ..Default::default()
            },
        )
    });
    let key = directory.to_string();
    let completed =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, created| {
            environment_completed(&key, result, created);
            Ok(())
        }));
    let folder = HSTRING::from(directory);
    if let Err(failure) = unsafe {
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, None, &completed)
    } {
        ENVIRONMENTS.with(|environments| environments.borrow_mut().remove(directory));
        return Err(format!(
            "the WebView2 environment of {directory}: {}",
            result_error("CreateCoreWebView2EnvironmentWithOptions", &failure)
        ));
    }
    Ok(())
}

/// Keeps the environment of directory and gives it to the regions that wait for it. It runs on the UI thread.
fn environment_completed(
    directory: &str,
    result: ::windows::core::Result<()>,
    created: Option<ICoreWebView2Environment>,
) {
    let outcome = match (result, created) {
        (Ok(()), Some(environment)) => Ok(environment),
        (Err(failure), _) => Err(format!(
            "the WebView2 environment of {directory} was not created: HRESULT {:#010x}",
            failure.code().0 as u32
        )),
        (Ok(()), None) => Err(format!(
            "the WebView2 environment of {directory} was not created: HRESULT 0x00000000"
        )),
    };
    let waiting = ENVIRONMENTS.with(|environments| {
        let mut environments = environments.borrow_mut();
        let Some(entry) = environments.get_mut(directory) else {
            return Vec::new();
        };
        match &outcome {
            Ok(environment) => entry.environment = Some(environment.clone()),
            Err(failure) => entry.failure = Some(failure.clone()),
        }
        std::mem::take(&mut entry.waiting)
    });
    for wait in waiting {
        wait(outcome.clone());
    }
}

/// Creates a hidden document region in the surface host, or a view when the options carry a view channel. The handle is valid at
/// once; the controller of WebView2 comes in a later turn of the message loop and takes the operations of the host that came before
/// it.
pub fn create_document(
    surface: Handle,
    options: DocumentOptions<'_>,
    changed: Box<dyn Fn(String)>,
) -> Result<Handle, String> {
    let refused = |cause: String| format!("cannot create a document view in this surface: {cause}");
    for (what, value) in [
        ("the data store directory", options.directory),
        ("the plugin folder", options.folder),
        ("the plugin id", options.plugin),
        ("the process label", options.label),
        // default: a document region has no view channel, whose text holds no NUL.
        ("the view channel", options.channel.unwrap_or("")),
    ] {
        if value.contains('\0') {
            return Err(refused(format!("{what} contains NUL")));
        }
    }
    let host = super::surface::host_of(surface, "the document region").map_err(refused)?;
    if !Path::new(options.directory).is_absolute() {
        return Err(refused(format!(
            "the data store directory {:?} is not absolute",
            options.directory
        )));
    }
    super::private_files::create_private_directories(Path::new(options.directory)).map_err(
        |e| {
            refused(format!(
                "the data store directory {}: {e}",
                options.directory
            ))
        },
    )?;
    let region = Rc::new(Region {
        host,
        options: RegionOptions {
            folder: options.folder.to_string(),
            plugin: options.plugin.to_string(),
            channel: options.channel.map(str::to_string),
        },
        changed,
        inner: RefCell::new(RegionInner {
            zoom: 1.0,
            state: Some(RegionState {
                url: String::new(),
                title: String::new(),
                loading: false,
                progress: 0.0,
                can_go_back: false,
                can_go_forward: false,
                error: None,
                scroll: RegionScroll::default(),
                history: RegionHistory {
                    entries: Vec::new(),
                    index: -1,
                    ids: Vec::new(),
                },
                link: String::new(),
                navigations: 0,
            }),
            ..Default::default()
        }),
    });
    let document = Rc::as_ptr(&region) as Handle;
    REGIONS.with(|regions| regions.borrow_mut().insert(document, region.clone()));
    let weak = Rc::downgrade(&region);
    if let Err(failure) = with_environment(
        options.directory,
        Box::new(move |environment| {
            if let Some(region) = weak.upgrade() {
                region.environment_ready(environment);
            }
        }),
    ) {
        REGIONS.with(|regions| regions.borrow_mut().remove(&document));
        return Err(refused(failure));
    }
    Ok(document)
}

impl Region {
    fn closed(&self) -> bool {
        self.inner.borrow().closed
    }

    fn core(&self) -> Option<ICoreWebView2> {
        self.inner.borrow().core.clone()
    }

    /// Asks the environment for the controller of the region in its host.
    fn environment_ready(self: Rc<Self>, environment: Result<ICoreWebView2Environment, String>) {
        if self.closed() {
            return;
        }
        let environment = match environment {
            Ok(environment) => environment,
            Err(failure) => return self.failed(failure),
        };
        self.inner.borrow_mut().environment = Some(environment.clone());
        let weak = Rc::downgrade(&self);
        let handler =
            CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, made| {
                match weak.upgrade() {
                    Some(region) => region.controller_ready(result, made),
                    // A region that is gone was closed, so its controller closes at once.
                    None => close_controller(made),
                }
                Ok(())
            }));
        if let Err(failure) =
            unsafe { environment.CreateCoreWebView2Controller(self.host, &handler) }
        {
            self.failed(result_error("CreateCoreWebView2Controller", &failure));
        }
    }

    /// Records a creation that WebView2 refused in the application log and in the state of the region.
    fn failed(&self, failure: String) {
        report_region(&failure);
        self.change(|state| state.error = Some(failure));
    }

    /// Takes the new controller of the region and applies the operations that the host made before it, in the order of the
    /// specification.
    fn controller_ready(
        self: Rc<Self>,
        result: ::windows::core::Result<()>,
        made: Option<ICoreWebView2Controller>,
    ) {
        let controller = match (result, made) {
            (Ok(()), Some(controller)) => controller,
            (result, made) => {
                close_controller(made);
                if !self.closed() {
                    let code = result.err().map_or(0, |e| e.code().0 as u32);
                    self.failed(format!(
                        "the controller of the document region was not created: HRESULT {code:#010x}"
                    ));
                }
                return;
            }
        };
        if self.closed() {
            close_controller(Some(controller));
            return;
        }
        let core = match unsafe { controller.CoreWebView2() } {
            Ok(core) => core,
            Err(failure) => {
                self.inner.borrow_mut().controller = Some(controller);
                return self.failed(result_error("get_CoreWebView2", &failure));
            }
        };
        {
            let mut inner = self.inner.borrow_mut();
            inner.controller = Some(controller);
            inner.core = Some(core);
        }
        if let Err(failure) = self.clone().watch() {
            return self.failed(failure);
        }
        self.place();
        if self.inner.borrow().zoom != 1.0 {
            self.apply_zoom();
        }
        if self.inner.borrow().dark.is_some() {
            self.apply_appearance();
        }
    }

    /// Navigates the region to the address that the host set before its script was added.
    fn script_added(&self) {
        let address = {
            let mut inner = self.inner.borrow_mut();
            inner.ready = true;
            inner.address.clone()
        };
        if !address.is_empty() {
            self.navigate();
        }
    }

    /// Subscribes to the events of the web view that change the state of the region, answers its requests at the local hosts, and
    /// adds the script of the region in its isolated world with the binding through which it reports.
    fn watch(self: Rc<Self>) -> Result<(), String> {
        let core = self.core().ok_or("the document region has no web view")?;
        let weak = Rc::downgrade(&self);
        let on = move |run: fn(&Rc<Region>)| {
            let weak = weak.clone();
            move || {
                if let Some(region) = weak.upgrade() {
                    run(&region);
                }
            }
        };
        let mut events = Vec::new();
        let mut token = 0i64;
        let weak = Rc::downgrade(&self);
        let started = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            if let Some(region) = weak.upgrade() {
                region.navigation_started(args);
            }
            Ok(())
        }));
        unsafe { core.add_NavigationStarting(&started, &mut token) }
            .map_err(|e| result_error("add_NavigationStarting", &e))?;
        events.push((RegionEvent::NavigationStarting, token));
        let loading = on(|region| region.content_loading());
        let handler = ContentLoadingEventHandler::create(Box::new(move |_, _| {
            loading();
            Ok(())
        }));
        unsafe { core.add_ContentLoading(&handler, &mut token) }
            .map_err(|e| result_error("add_ContentLoading", &e))?;
        events.push((RegionEvent::ContentLoading, token));
        let source = on(|region| region.source_changed());
        let handler = SourceChangedEventHandler::create(Box::new(move |_, _| {
            source();
            Ok(())
        }));
        unsafe { core.add_SourceChanged(&handler, &mut token) }
            .map_err(|e| result_error("add_SourceChanged", &e))?;
        events.push((RegionEvent::SourceChanged, token));
        let title = on(|region| region.title_changed());
        let handler = DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
            title();
            Ok(())
        }));
        unsafe { core.add_DocumentTitleChanged(&handler, &mut token) }
            .map_err(|e| result_error("add_DocumentTitleChanged", &e))?;
        events.push((RegionEvent::DocumentTitleChanged, token));
        let history = on(|region| region.clone().history_changed());
        let handler = HistoryChangedEventHandler::create(Box::new(move |_, _| {
            history();
            Ok(())
        }));
        unsafe { core.add_HistoryChanged(&handler, &mut token) }
            .map_err(|e| result_error("add_HistoryChanged", &e))?;
        events.push((RegionEvent::HistoryChanged, token));
        let weak = Rc::downgrade(&self);
        let handler = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            if let Some(region) = weak.upgrade() {
                region.navigation_completed(args);
            }
            Ok(())
        }));
        unsafe { core.add_NavigationCompleted(&handler, &mut token) }
            .map_err(|e| result_error("add_NavigationCompleted", &e))?;
        events.push((RegionEvent::NavigationCompleted, token));
        let weak = Rc::downgrade(&self);
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            if let (Some(region), Some(args)) = (weak.upgrade(), args) {
                region.resource_requested(&args);
            }
            Ok(())
        }));
        unsafe { core.add_WebResourceRequested(&handler, &mut token) }
            .map_err(|e| result_error("add_WebResourceRequested", &e))?;
        events.push((RegionEvent::WebResourceRequested, token));
        self.inner.borrow_mut().events = events;
        let filter = HSTRING::from(REQUEST_FILTER);
        unsafe {
            core.AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
        }
        .map_err(|e| result_error("AddWebResourceRequestedFilter", &e))?;
        let weak = Rc::downgrade(&self);
        self.receive("Runtime.bindingCalled", move |parameters| {
            if let Some(region) = weak.upgrade() {
                region.binding_called(&parameters);
            }
        })?;
        let weak = Rc::downgrade(&self);
        self.receive("Target.attachedToTarget", move |parameters| {
            if let Some(region) = weak.upgrade() {
                region.attached_to_target(&parameters);
            }
        })?;
        // The DevTools Protocol answers the calls of a web view in their order, so the answer of the script is the last: the region
        // navigates after it, and the script runs in the first document.
        let weak = Rc::downgrade(&self);
        self.add_script(
            "",
            Some(Box::new(move |_| {
                if let Some(region) = weak.upgrade() {
                    region.script_added();
                }
            })),
        )
    }

    /// Subscribes invoke to the DevTools event of the name of every session of the web view, with the parameters of each event.
    fn receive(&self, event: &str, invoke: impl Fn(String) + 'static) -> Result<(), String> {
        let core = self.core().ok_or("the document region has no web view")?;
        let name = HSTRING::from(event);
        let receiver = unsafe { core.GetDevToolsProtocolEventReceiver(&name) }
            .map_err(|e| result_error(&format!("GetDevToolsProtocolEventReceiver {event}"), &e))?;
        let handler =
            DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                match devtools_parameters(args) {
                    Ok(parameters) => invoke(parameters),
                    Err(failure) => report_region(failure),
                }
                Ok(())
            }));
        let mut token = 0i64;
        unsafe { receiver.add_DevToolsProtocolEventReceived(&handler, &mut token) }
            .map_err(|e| result_error(&format!("add_DevToolsProtocolEventReceived {event}"), &e))?;
        self.inner.borrow_mut().receivers.push((receiver, token));
        Ok(())
    }

    /// Adds the script of the region with its binding to the frames of a session of the DevTools Protocol, "" for the session of
    /// the page, and attaches the frames of other sites that the frames of the session hold. added runs at the answer of the script,
    /// the last of the calls. The isolated world of the script exists only while the Page domain is enabled, and
    /// Runtime.bindingCalled comes only while the Runtime domain is enabled; on Windows the binding was never called without
    /// Page.enable. A frame of another site is a target of its own, which waits for the DevTools Protocol at its start, so its
    /// script runs before the scripts of the frame.
    fn add_script(
        &self,
        session: &str,
        added: Option<Box<dyn FnOnce(String)>>,
    ) -> Result<(), String> {
        let script =
            serde_json::json!({"source": REGION_SCRIPT, "worldName": REGION_WORLD}).to_string();
        let binding =
            serde_json::json!({"name": REGION_BINDING, "executionContextName": REGION_WORLD})
                .to_string();
        for (method, params) in [
            ("Page.enable", "{}".to_string()),
            ("Runtime.enable", "{}".to_string()),
            ("Runtime.addBinding", binding),
            (
                "Target.setAutoAttach",
                r#"{"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true}"#.to_string(),
            ),
        ] {
            self.devtools_in(session, method, &params, None)?;
        }
        self.devtools_in(
            session,
            "Page.addScriptToEvaluateOnNewDocument",
            &script,
            added,
        )
    }

    /// Adds the script of the region to a frame of another site that the region attached and lets the frame run. Another target
    /// that the region attached, such as a worker, only runs on.
    fn attached_to_target(&self, parameters: &str) {
        #[derive(serde::Deserialize)]
        struct Target {
            #[serde(rename = "type", default)]
            kind: String,
        }
        #[derive(serde::Deserialize)]
        struct Attached {
            #[serde(rename = "sessionId", default)]
            session: String,
            #[serde(rename = "targetInfo")]
            target: Option<Target>,
        }
        let attached = match serde_json::from_str::<Attached>(parameters) {
            Ok(attached) if !attached.session.is_empty() => attached,
            _ => {
                return report_region(format!(
                    "Target.attachedToTarget names no session: {parameters}"
                ));
            }
        };
        if attached
            .target
            .is_some_and(|target| target.kind == "iframe")
            && let Err(failure) = self.add_script(&attached.session, None)
        {
            report_region(failure);
        }
        if let Err(failure) = self.devtools_in(
            &attached.session,
            "Runtime.runIfWaitingForDebugger",
            "{}",
            None,
        ) {
            report_region(failure);
        }
    }

    /// Calls method of the DevTools Protocol in session, "" for the session of the page, and gives the JSON answer to answered when
    /// the region is open; a refusal that comes later is written to the application log.
    fn devtools_in(
        &self,
        session: &str,
        method: &str,
        params: &str,
        answered: Option<Box<dyn FnOnce(String)>>,
    ) -> Result<(), String> {
        let region = self as *const Region as Handle;
        self.call_devtools(
            session,
            method,
            params,
            Box::new(move |answer| match answer {
                Err(failure) => report_region(failure),
                Ok(answer) => {
                    if let Some(answered) = answered
                        && region_of(region).is_some()
                    {
                        answered(answer);
                    }
                }
            }),
        )
    }

    /// Calls method of the DevTools Protocol in session, "" for the session of the page, with params, and gives done the JSON answer
    /// or the refusal when the call ends. A session other than the page goes through CallDevToolsProtocolMethodForSession of
    /// ICoreWebView2_11.
    fn call_devtools(
        &self,
        session: &str,
        method: &str,
        params: &str,
        done: Box<dyn FnOnce(Result<String, String>)>,
    ) -> Result<(), String> {
        let core = self.core().ok_or("the document region has no web view")?;
        let name = method.to_string();
        let handler =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, answer| {
                done(match result {
                    Ok(()) => Ok(answer),
                    Err(failure) => Err(format!("{}: {answer}", result_error(&name, &failure))),
                });
                Ok(())
            }));
        let method_text = HSTRING::from(method);
        let params_text = HSTRING::from(params);
        if session.is_empty() {
            return unsafe {
                core.CallDevToolsProtocolMethod(&method_text, &params_text, &handler)
            }
            .map_err(|e| result_error(method, &e));
        }
        let core = core
            .cast::<ICoreWebView2_11>()
            .map_err(|e| result_error("ICoreWebView2_11", &e))?;
        let session_text = HSTRING::from(session);
        unsafe {
            core.CallDevToolsProtocolMethodForSession(
                &session_text,
                &method_text,
                &params_text,
                &handler,
            )
        }
        .map_err(|e| result_error(method, &e))
    }

    /// Changes the state of the region and gives it to the host.
    fn change(&self, edit: impl FnOnce(&mut RegionState)) {
        let text = {
            let mut inner = self.inner.borrow_mut();
            let Some(state) = inner.state.as_mut() else {
                return;
            };
            edit(state);
            serde_json::to_string(state)
        };
        match text {
            Ok(text) => (self.changed)(text),
            Err(failure) => report_region(format!("the state is not JSON: {failure}")),
        }
    }

    /// Counts a navigation that starts, keeps its address until it completes and marks the region loading.
    fn navigation_started(&self, args: Option<ICoreWebView2NavigationStartingEventArgs>) {
        let address = match args {
            Some(args) => read_text("get_Uri", |text| unsafe { args.Uri(text) }),
            None => Err("get_Uri: the event has no arguments".to_string()),
        };
        // default: the failure is recorded, and the navigation keeps no address, as a navigation of the Go region does.
        let address = address.unwrap_or_else(|failure| {
            report_region(failure);
            String::new()
        });
        self.inner.borrow_mut().navigating = address;
        self.change(|state| {
            state.navigations += 1;
            state.loading = true;
            state.progress = 0.0;
            state.error = None;
        });
    }

    /// Reads the address of the document.
    fn source_changed(&self) {
        let Some(core) = self.core() else { return };
        match read_text("get_Source", |text| unsafe { core.Source(text) }) {
            Ok(source) => self.change(|state| state.url = source),
            Err(failure) => report_region(failure),
        }
    }

    /// Reads the title of the document.
    fn title_changed(&self) {
        let Some(core) = self.core() else { return };
        match read_text("get_DocumentTitle", |text| unsafe {
            core.DocumentTitle(text)
        }) {
            Ok(title) => self.change(|state| state.title = title),
            Err(failure) => report_region(failure),
        }
    }

    /// Reads whether the web view can go back and forward, and reads its session history through the DevTools Protocol.
    fn history_changed(self: Rc<Self>) {
        let Some(core) = self.core() else { return };
        let mut back = BOOL::default();
        if let Err(failure) = unsafe { core.CanGoBack(&mut back) } {
            return report_region(result_error("get_CanGoBack", &failure));
        }
        let mut forward = BOOL::default();
        if let Err(failure) = unsafe { core.CanGoForward(&mut forward) } {
            return report_region(result_error("get_CanGoForward", &failure));
        }
        self.change(|state| {
            state.can_go_back = back.as_bool();
            state.can_go_forward = forward.as_bool();
        });
        let weak = Rc::downgrade(&self);
        if let Err(failure) = self.devtools_in(
            "",
            "Page.getNavigationHistory",
            "{}",
            Some(Box::new(move |answer| {
                if let Some(region) = weak.upgrade() {
                    region.history_read(&answer);
                }
            })),
        ) {
            report_region(failure);
        }
    }

    /// Keeps the session history of an answer of Page.getNavigationHistory and sends it.
    fn history_read(&self, answer: &str) {
        #[derive(serde::Deserialize)]
        struct Entry {
            id: i64,
            url: String,
            title: String,
        }
        #[derive(serde::Deserialize)]
        struct Read {
            #[serde(rename = "currentIndex")]
            current: i64,
            entries: Vec<Entry>,
        }
        let read = match serde_json::from_str::<Read>(answer) {
            Ok(read) => read,
            Err(failure) => {
                return report_region(format!(
                    "Page.getNavigationHistory answered no history: {failure}"
                ));
            }
        };
        let history = RegionHistory {
            ids: read.entries.iter().map(|entry| entry.id).collect(),
            entries: read
                .entries
                .into_iter()
                .map(|entry| RegionEntry {
                    url: entry.url,
                    title: entry.title,
                })
                .collect(),
            index: read.current,
        };
        self.change(|state| state.history = history);
    }

    /// Ends the load and records the web error status of a navigation that failed.
    fn navigation_completed(&self, args: Option<ICoreWebView2NavigationCompletedEventArgs>) {
        self.inner.borrow_mut().navigating.clear();
        let mut error = None;
        if let Some(args) = args {
            let mut success = BOOL::default();
            if let Err(failure) = unsafe { args.IsSuccess(&mut success) } {
                report_region(result_error("get_IsSuccess", &failure));
            } else if !success.as_bool() {
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                if let Err(failure) = unsafe { args.WebErrorStatus(&mut status) } {
                    report_region(result_error("get_WebErrorStatus", &failure));
                } else if status.0 != WEB_ERROR_STATUS_OPERATION_CANCELED {
                    error = Some(
                        usize::try_from(status.0)
                            .ok()
                            .and_then(|index| WEB_ERROR_STATUS_NAMES.get(index))
                            .map_or_else(
                                || format!("web error status {}", status.0),
                                |name| (*name).to_string(),
                            ),
                    );
                }
            }
        }
        self.change(|state| {
            state.loading = false;
            state.progress = 1.0;
            if error.is_some() {
                state.error = error;
            }
        });
    }

    /// Marks the commit of a main frame document, which replaces every frame document, so every form flag is cleared.
    fn content_loading(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.committed = true;
        inner.forms.clear();
    }

    /// Takes a report of the script of the region: {form: {frame, edited}}, {press}, {scroll: {x, y}} or {link}.
    fn binding_called(&self, parameters: &str) {
        #[derive(serde::Deserialize)]
        struct Call {
            name: String,
            payload: String,
        }
        #[derive(serde::Deserialize)]
        struct Form {
            #[serde(default)]
            frame: String,
            #[serde(default)]
            edited: bool,
        }
        #[derive(serde::Deserialize)]
        struct Report {
            scroll: Option<RegionScroll>,
            link: Option<String>,
            form: Option<Form>,
            #[serde(default)]
            press: bool,
        }
        let call = match serde_json::from_str::<Call>(parameters) {
            Ok(call) => call,
            Err(failure) => {
                return report_region(format!("Runtime.bindingCalled is not JSON: {failure}"));
            }
        };
        // silent: a binding of another name belongs to another script of the web view, which receives it itself.
        if call.name != REGION_BINDING {
            return;
        }
        let report = match serde_json::from_str::<Report>(&call.payload) {
            Ok(report) => report,
            Err(failure) => {
                return report_region(format!(
                    "the report of the region script is not JSON: {failure}"
                ));
            }
        };
        if report.press {
            let event = self.inner.borrow().event.clone();
            // silent: a region without an event receiver drops the press, as on the other systems.
            if let Some(event) = event {
                event(r#"{"type":"click"}"#.to_string());
            }
            return;
        }
        if let Some(form) = report.form {
            if form.frame.is_empty() {
                return report_region("the form report of the region script names no frame");
            }
            let mut inner = self.inner.borrow_mut();
            if form.edited {
                inner.forms.insert(form.frame);
            } else {
                inner.forms.remove(&form.frame);
            }
            return;
        }
        self.change(|state| {
            if let Some(scroll) = report.scroll {
                state.scroll = scroll;
            }
            if let Some(link) = report.link {
                state.link = link;
            }
        });
    }

    /// Navigates the web view to the address of the region.
    fn navigate(&self) {
        let Some(core) = self.core() else { return };
        let address = self.inner.borrow().address.clone();
        let text = HSTRING::from(address.as_str());
        if let Err(failure) = unsafe { core.Navigate(&text) } {
            report_region(result_error(&format!("Navigate {address}"), &failure));
        }
    }

    /// Sets the zoom factor of the controller.
    fn apply_zoom(&self) {
        let (controller, zoom) = {
            let inner = self.inner.borrow();
            (inner.controller.clone(), inner.zoom)
        };
        if let Some(controller) = controller
            && let Err(failure) = unsafe { controller.SetZoomFactor(zoom) }
        {
            report_region(result_error("put_ZoomFactor", &failure));
        }
    }

    /// Sets the preferred color scheme of the profile of the web view.
    fn apply_appearance(&self) {
        let (core, dark) = {
            let inner = self.inner.borrow();
            (inner.core.clone(), inner.dark)
        };
        let (Some(core), Some(dark)) = (core, dark) else {
            return;
        };
        let scheme = if dark {
            COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
        } else {
            COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
        };
        let set = core
            .cast::<ICoreWebView2_13>()
            .and_then(|core| unsafe { core.Profile() })
            .and_then(|profile| unsafe { profile.SetPreferredColorScheme(scheme) });
        if let Err(failure) = set {
            report_region(result_error("web view color scheme", &failure));
        }
    }

    /// Sets the bounds of the controller from the insets of the region in the client area of its host and its visibility; a region
    /// that the host has not placed stays hidden.
    fn place(&self) {
        let (controller, frame) = {
            let inner = self.inner.borrow();
            (inner.controller.clone(), inner.frame)
        };
        let Some(controller) = controller else { return };
        if frame.placed {
            match region_bounds(self.host, &frame) {
                Ok(bounds) => {
                    if let Err(failure) = unsafe { controller.SetBounds(bounds) } {
                        report_region(result_error("put_Bounds", &failure));
                    }
                }
                Err(failure) => return report_region(failure),
            }
        }
        if let Err(failure) = unsafe { controller.SetIsVisible(frame.visible) } {
            report_region(result_error("put_IsVisible", &failure));
        }
    }

    /// Ends the subscriptions of the region and closes its controller; a controller that comes later is closed at once.
    fn close(&self) {
        let (core, controller, events, receivers, box_replies) = {
            let mut inner = self.inner.borrow_mut();
            inner.closed = true;
            (
                inner.core.take(),
                inner.controller.take(),
                std::mem::take(&mut inner.events),
                std::mem::take(&mut inner.receivers),
                std::mem::take(&mut inner.box_replies),
            )
        };
        // A box query answers once: the close answers each one that waits, and an answer of WebView2 after the close finds no reply.
        for reply in box_replies.into_values() {
            reply(REGION_CLOSED_REPLY.to_string());
        }
        for (receiver, token) in receivers {
            if let Err(failure) = unsafe { receiver.remove_DevToolsProtocolEventReceived(token) } {
                report_region(result_error(
                    "remove_DevToolsProtocolEventReceived",
                    &failure,
                ));
            }
        }
        if let Some(core) = core {
            for (event, token) in events {
                let removed = unsafe {
                    match event {
                        RegionEvent::NavigationStarting => core.remove_NavigationStarting(token),
                        RegionEvent::ContentLoading => core.remove_ContentLoading(token),
                        RegionEvent::SourceChanged => core.remove_SourceChanged(token),
                        RegionEvent::DocumentTitleChanged => {
                            core.remove_DocumentTitleChanged(token)
                        }
                        RegionEvent::HistoryChanged => core.remove_HistoryChanged(token),
                        RegionEvent::NavigationCompleted => core.remove_NavigationCompleted(token),
                        RegionEvent::WebResourceRequested => {
                            core.remove_WebResourceRequested(token)
                        }
                    }
                };
                if let Err(failure) = removed {
                    report_region(result_error("remove event", &failure));
                }
            }
        }
        close_controller(controller);
    }
}

/// Closes a controller that no region holds.
fn close_controller(controller: Option<ICoreWebView2Controller>) {
    if let Some(controller) = controller
        && let Err(failure) = unsafe { controller.Close() }
    {
        report_region(result_error("Close", &failure));
    }
}

/// Reads the parameters of a DevTools event.
fn devtools_parameters(
    args: Option<ICoreWebView2DevToolsProtocolEventReceivedEventArgs>,
) -> Result<String, String> {
    let args = args.ok_or("get_ParameterObjectAsJson: the event has no arguments")?;
    read_text("get_ParameterObjectAsJson", |text| unsafe {
        args.ParameterObjectAsJson(text)
    })
}

/// The rectangle of frame in the client area of host, in pixels: each inset converted with the DPI of the window of the host and
/// rounded to the nearest pixel. Insets that meet leave the rectangle without size.
fn region_bounds(host: HWND, frame: &RegionFrame) -> Result<RECT, String> {
    let dpi = unsafe { GetDpiForWindow(host) };
    if dpi == 0 {
        return Err(format!(
            "the surface host {:#x} has no DPI",
            host.0 as Handle
        ));
    }
    let mut client = RECT::default();
    unsafe { GetClientRect(host, &mut client) }
        .map_err(|e| format!("GetClientRect {:#x}: {e}", host.0 as Handle))?;
    let scale = f64::from(dpi) / 96.0;
    // The insets are finite, and a window holds far fewer pixels than i32 counts.
    let pixels = |inset: f64| (inset * scale).round() as i32;
    let left = pixels(frame.insets.left);
    let top = pixels(frame.insets.top);
    Ok(RECT {
        left,
        top,
        right: (client.right - pixels(frame.insets.right)).max(left),
        bottom: (client.bottom - pixels(frame.insets.bottom)).max(top),
    })
}

/// The regions of host.
fn regions_of(host: HWND) -> Vec<Rc<Region>> {
    REGIONS.with(|regions| {
        regions
            .borrow()
            .values()
            .filter(|region| region.host == host)
            .cloned()
            .collect()
    })
}

/// Places the regions of host again with their insets, after a change of its client size.
pub(super) fn place_documents_of(host: HWND) {
    for region in regions_of(host) {
        let placed = {
            let inner = region.inner.borrow();
            inner.controller.is_some() && inner.frame.placed
        };
        if placed {
            region.place();
        }
    }
}

/// Closes the regions of a host that is destroyed, whose windows Windows destroys with it.
pub(super) fn close_documents_of(host: HWND) {
    for region in regions_of(host) {
        REGIONS.with(|regions| {
            regions
                .borrow_mut()
                .remove(&(Rc::as_ptr(&region) as Handle))
        });
        region.close();
    }
}

/// Opens an http, https, file or soksak address; it answers false for another address and for a closed region.
pub fn load_document(document: Handle, address: &str) -> Result<bool, String> {
    let Some(region) = region_of(document) else {
        return Ok(false);
    };
    if address.contains('\0') {
        return Ok(false);
    }
    let Some((scheme, _)) = address.split_once(':') else {
        return Ok(false);
    };
    if !["http", "https", "file", "soksak"].contains(&scheme.to_ascii_lowercase().as_str()) {
        return Ok(false);
    }
    let ready = {
        let mut inner = region.inner.borrow_mut();
        inner.address = web_address(address);
        if region.options.channel.is_some() {
            let (_, path) = owner_of_request(&inner.address);
            inner.view_page = decoded_path(&path);
        }
        inner.ready
    };
    if ready {
        region.navigate();
    }
    Ok(true)
}

/// Sets the page zoom of the document. It answers false when the value is not a finite positive number and for a closed region.
pub fn zoom_document(document: Handle, zoom: f64) -> Result<bool, String> {
    let Some(region) = region_of(document) else {
        return Ok(false);
    };
    if !zoom.is_finite() || zoom <= 0.0 {
        return Ok(false);
    }
    region.inner.borrow_mut().zoom = zoom;
    region.apply_zoom();
    Ok(true)
}

/// The actions of go_document.
const GO_BACK: i32 = 0;
const GO_FORWARD: i32 = 1;
const GO_RELOAD: i32 = 2;
const GO_STOP: i32 = 3;
const GO_ENTRY: i32 = 4;

/// Runs back 0, forward 1, reload 2, stop 3 and the history entry 4 at offset, and answers whether it ran. A region whose
/// controller has not come has no history and runs nothing.
pub fn go_document(document: Handle, action: i32, offset: i32) -> Result<bool, String> {
    let Some(region) = region_of(document) else {
        return Ok(false);
    };
    let Some(core) = region.core() else {
        return Ok(false);
    };
    let ran = match action {
        GO_BACK | GO_FORWARD => {
            let mut can = BOOL::default();
            let read = if action == GO_BACK {
                unsafe { core.CanGoBack(&mut can) }
            } else {
                unsafe { core.CanGoForward(&mut can) }
            };
            if read.is_err() || !can.as_bool() {
                return Ok(false);
            }
            if action == GO_BACK {
                unsafe { core.GoBack() }.is_ok()
            } else {
                unsafe { core.GoForward() }.is_ok()
            }
        }
        GO_RELOAD => unsafe { core.Reload() }.is_ok(),
        GO_STOP => unsafe { core.Stop() }.is_ok(),
        GO_ENTRY => {
            let entry = {
                let inner = region.inner.borrow();
                let Some(history) = inner.state.as_ref().map(|state| &state.history) else {
                    return Ok(false);
                };
                let target = history.index + i64::from(offset);
                if offset == 0 || target < 0 {
                    return Ok(false);
                }
                let Some(id) = usize::try_from(target)
                    .ok()
                    .and_then(|target| history.ids.get(target))
                else {
                    return Ok(false);
                };
                *id
            };
            if let Err(failure) = region.devtools_in(
                "",
                "Page.navigateToHistoryEntry",
                &format!(r#"{{"entryId":{entry}}}"#),
                None,
            ) {
                report_region(failure);
                return Ok(false);
            }
            true
        }
        _ => false,
    };
    Ok(ran)
}

/// Sets the preferred color scheme of the profile of the region, which its documents follow.
pub fn set_document_appearance(document: Handle, dark: bool) -> Result<(), String> {
    let Some(region) = region_of(document) else {
        report_region("the appearance names no document region");
        return Ok(());
    };
    region.inner.borrow_mut().dark = Some(dark);
    region.apply_appearance();
    Ok(())
}

/// Sets the document region with the CSS pixel insets of its surface and shows or hides it.
pub fn place_document(document: Handle, insets: Insets, visible: bool) -> Result<(), String> {
    let Some(region) = region_of(document) else {
        report_region("the placement names no document region");
        return Ok(());
    };
    let Insets {
        left,
        top,
        right,
        bottom,
    } = insets;
    if [left, top, right, bottom]
        .iter()
        .any(|inset| !inset.is_finite())
    {
        report_region(format!(
            "the placement has an inset that is not finite: {left}, {top}, {right}, {bottom}"
        ));
        return Ok(());
    }
    region.inner.borrow_mut().frame = RegionFrame {
        insets,
        visible,
        placed: true,
    };
    region.place();
    Ok(())
}

/// Removes the document region: it ends its subscriptions and closes its controller.
pub fn close_document(document: Handle) -> Result<(), String> {
    let Some(region) = REGIONS.with(|regions| regions.borrow_mut().remove(&document)) else {
        report_region("the close names no document region");
        return Ok(());
    };
    region.close();
    Ok(())
}

/// The reply of a query and a box query of a region that is closed.
const REGION_CLOSED_REPLY: &str = r#"{"error":"the document region is closed"}"#;

/// The JSON reply {error} of a refusal.
fn refusal_reply(text: &str) -> String {
    serde_json::json!({ "error": text }).to_string()
}

/// Answers the media, capture and form state of the region (docs/spec/native-surfaces.md#document-regions-on-windows): media is
/// the audible audio of the web view while it is not muted, capture is false because WebView2 reports no capture state, and form
/// is whether a frame document holds a form flag. The reply comes during the call.
pub fn query_document(
    document: Handle,
    reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    let Some(region) = region_of(document) else {
        reply(REGION_CLOSED_REPLY.to_string());
        return Ok(());
    };
    let media = match region.audible() {
        Ok(media) => media,
        Err(failure) => {
            reply(refusal_reply(&failure));
            return Ok(());
        }
    };
    let form = !region.inner.borrow().forms.is_empty();
    reply(serde_json::json!({ "media": media, "capture": false, "form": form }).to_string());
    Ok(())
}

/// The fixed script of the box query (docs/spec/native-surfaces.md#box-query), a function of the selector and the JSON text of the
/// property names that returns the JSON text of its reply. Each refusal is an error object.
const BOXES_FUNCTION: &str = r#"function (selector, properties) {
  const measure = () => {
    let names;
    try { names = JSON.parse(properties); } catch (error) { return { error: "properties must be a JSON array" }; }
    if (!Array.isArray(names)) return { error: "properties must be an array" };
    for (const name of names) {
      if (typeof name !== "string") return { error: "property must be a string" };
      if (!/^[a-z][a-z0-9-]*$/.test(name) || !CSS.supports(name, "inherit")) return { error: "unknown style property " + name };
    }
    let found;
    try { found = document.querySelectorAll(selector); } catch (error) { return { error: "invalid selector " + selector + ": " + error.message }; }
    const boxes = [];
    for (const element of Array.prototype.slice.call(found, 0, 500)) {
      const rect = element.getBoundingClientRect();
      const computed = getComputedStyle(element);
      const style = {};
      for (const name of names) style[name] = computed.getPropertyValue(name);
      boxes.push({ x: rect.x, y: rect.y, width: rect.width, height: rect.height, style });
    }
    return { total: found.length, truncated: found.length > 500, boxes };
  };
  return JSON.stringify(measure());
}"#;

/// Measures the elements of the main frame document of the region that match selector, in the isolated world of the script of the
/// region (docs/spec/native-surfaces.md#document-regions-on-windows). A refusal before the script replies during the call, and the
/// reply of the script comes later on the UI thread.
pub fn box_document(
    document: Handle,
    selector: &str,
    properties: &str,
    reply: Box<dyn FnOnce(String) + Send>,
) -> Result<(), String> {
    let Some(region) = region_of(document) else {
        reply(REGION_CLOSED_REPLY.to_string());
        return Ok(());
    };
    if selector.is_empty() {
        reply(refusal_reply("selector must not be empty"));
        return Ok(());
    }
    let number = {
        let mut inner = region.inner.borrow_mut();
        if !inner.committed {
            drop(inner);
            reply(refusal_reply("the document region shows no page"));
            return Ok(());
        }
        inner.box_count += 1;
        let number = inner.box_count;
        inner.box_replies.insert(number, reply);
        number
    };
    region.measure(number, selector, properties);
    Ok(())
}

/// Answers an empty interaction state for an open region, because WebView2 serializes no session history
/// (docs/spec/native-surfaces.md#document-regions-on-windows), and none for a closed region.
pub fn document_interaction_state(document: Handle) -> Result<Option<String>, String> {
    Ok(region_of(document).map(|_| String::new()))
}

/// The end of a call in the isolated world of the script of a region: the value of the function or the refusal.
type WorldDone = Box<dyn FnOnce(Result<serde_json::Value, String>)>;

impl Region {
    /// Tells whether the web view of the region plays audible audio and is not muted. A region whose controller has not come has
    /// played nothing.
    fn audible(&self) -> Result<bool, String> {
        let Some(core) = self.core() else {
            return Ok(false);
        };
        let core = core
            .cast::<ICoreWebView2_8>()
            .map_err(|e| result_error("ICoreWebView2_8", &e))?;
        let mut playing = BOOL::default();
        unsafe { core.IsDocumentPlayingAudio(&mut playing) }
            .map_err(|e| result_error("get_IsDocumentPlayingAudio", &e))?;
        let mut muted = BOOL::default();
        unsafe { core.IsMuted(&mut muted) }.map_err(|e| result_error("get_IsMuted", &e))?;
        Ok(playing.as_bool() && !muted.as_bool())
    }

    /// Runs the box query number with the fixed script in the isolated world of the main frame.
    fn measure(self: &Rc<Self>, number: u64, selector: &str, properties: &str) {
        let weak = Rc::downgrade(self);
        let answer = move |text: String| {
            // silent: the close answered the query already.
            let Some(reply) = weak
                .upgrade()
                .and_then(|region| region.inner.borrow_mut().box_replies.remove(&number))
            else {
                return;
            };
            reply(text);
        };
        self.call_in_world(
            BOXES_FUNCTION,
            vec![selector.into(), properties.into()],
            Box::new(move |value| match value {
                Err(failure) => answer(refusal_reply(&failure)),
                Ok(serde_json::Value::String(text)) => answer(text),
                Ok(_) => answer(refusal_reply(
                    "box query returned a value that is not JSON text",
                )),
            }),
        );
    }

    /// Calls the function declaration with arguments in the isolated world of the script of the region in the main frame, and gives
    /// done its value or its refusal: Page.getFrameTree names the main frame, Page.createIsolatedWorld answers the execution context
    /// of the world of the script in it, which Chromium creates once for each frame and name, and Runtime.callFunctionOn calls the
    /// function there.
    fn call_in_world(
        self: &Rc<Self>,
        function: &'static str,
        arguments: Vec<serde_json::Value>,
        done: WorldDone,
    ) {
        let weak = Rc::downgrade(self);
        self.call_for_world(
            "Page.getFrameTree",
            serde_json::json!({}),
            done,
            move |result, done| {
                let frame = serde_json::from_str::<serde_json::Value>(&result)
                    .ok()
                    .and_then(|tree| {
                        tree["frameTree"]["frame"]["id"]
                            .as_str()
                            .map(str::to_string)
                    })
                    .filter(|id| !id.is_empty());
                let Some(frame) = frame else {
                    return done(Err(format!(
                        "Page.getFrameTree answered no main frame: {result}"
                    )));
                };
                let Some(region) = weak.upgrade() else {
                    return done(Err("the document region is closed".into()));
                };
                let weak = Rc::downgrade(&region);
                region.call_for_world(
                    "Page.createIsolatedWorld",
                    serde_json::json!({ "frameId": frame, "worldName": REGION_WORLD }),
                    done,
                    move |result, done| {
                        let context = serde_json::from_str::<serde_json::Value>(&result)
                            .ok()
                            .and_then(|world| world["executionContextId"].as_i64());
                        let Some(context) = context else {
                            return done(Err(format!(
                                "Page.createIsolatedWorld answered no execution context: {result}"
                            )));
                        };
                        let Some(region) = weak.upgrade() else {
                            return done(Err("the document region is closed".into()));
                        };
                        let values: Vec<serde_json::Value> = arguments
                            .into_iter()
                            .map(|argument| serde_json::json!({ "value": argument }))
                            .collect();
                        region.call_for_world(
                            "Runtime.callFunctionOn",
                            serde_json::json!({
                                "functionDeclaration": function,
                                "executionContextId": context,
                                "arguments": values,
                                "returnByValue": true,
                                "awaitPromise": true,
                            }),
                            done,
                            |result, done| done(function_value(&result)),
                        );
                    },
                );
            },
        );
    }

    /// Calls method of the DevTools Protocol of the page with params for a call in the isolated world, and gives answered its answer
    /// with done; a refusal of the call, during it or later, goes to done.
    fn call_for_world(
        &self,
        method: &str,
        params: serde_json::Value,
        done: WorldDone,
        answered: impl FnOnce(String, WorldDone) + 'static,
    ) {
        // The completion of WebView2 receives done, and a call that WebView2 refuses drops its completion uncalled, so done waits in a
        // slot that the refusal takes it from.
        let slot = Rc::new(RefCell::new(Some(done)));
        let given = slot.clone();
        let called = self.call_devtools(
            "",
            method,
            &params.to_string(),
            Box::new(move |answer| {
                let Some(done) = given.borrow_mut().take() else {
                    return;
                };
                match answer {
                    Ok(answer) => answered(answer, done),
                    Err(failure) => done(Err(failure)),
                }
            }),
        );
        if let Err(failure) = called
            && let Some(done) = slot.borrow_mut().take()
        {
            done(Err(failure));
        }
    }
}

/// The value of an answer of Runtime.callFunctionOn, or the description of its exception.
fn function_value(result: &str) -> Result<serde_json::Value, String> {
    let Ok(called) = serde_json::from_str::<serde_json::Value>(result) else {
        return Err(format!(
            "Runtime.callFunctionOn answered no result: {result}"
        ));
    };
    let details = &called["exceptionDetails"];
    if !details.is_null() {
        let description = details["exception"]["description"]
            .as_str()
            .filter(|text| !text.is_empty());
        let text = description.or_else(|| details["text"].as_str());
        // default: an exception with neither a description nor a text is refused with the empty text, as the Go region reads it.
        return Err(text.unwrap_or_default().to_string());
    }
    Ok(called["result"]["value"].clone())
}

// The requests of the web views of the regions and the views at their local hosts
// (docs/spec/native-surfaces.md#document-regions-on-windows): each web view adds the filter http://soksak.* and answers a request
// of http://soksak.<owner>.localhost/<path> in WebResourceRequested with a response of its environment. A request whose address
// names no owner gets no response and goes to the network.

/// The filter of the requests that a web view answers: every address at a host that starts with soksak., whose owner
/// owner_of_request reads.
const REQUEST_FILTER: &str = "http://soksak.*";

/// The path of the default icon request of the browser on Windows: WebView2 requests it of the host of a page that declares no
/// icon.
const DEFAULT_ICON_PATH: &str = "/favicon.ico";

/// The owner of the core root of the views (docs/spec/plugin-processes.md, rule 4).
const CORE_HOST: &str = "core";

/// The flags of SHCreateStreamOnFileEx: a stream that reads the file and lets other readers open it (STGM_READ |
/// STGM_SHARE_DENY_NONE).
const STREAM_READ_SHARED: u32 = 0x0000_0040;

/// The content type of a plugin file by its extension, application/octet-stream for any other extension.
fn plugin_file_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        // default: a file without an extension has the type of any other extension.
        .unwrap_or_default();
    match extension.as_str() {
        "html" => "text/html",
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// The patterns of the insertion of the view import map.
static VIEW_PAGE_DOCTYPE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)^<!doctype[^>]*>").expect("the doctype pattern compiles")
});
static VIEW_PAGE_IMPORT_MAP: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r#"(?i)<script\b[^>]*\btype\s*=\s*["']?importmap\b"#)
        .expect("the import map pattern compiles")
});
static VIEW_PAGE_SCRIPT_END: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"(?i)</script").expect("the script end pattern compiles"));

/// Inserts import_map after the doctype of page with the rule of the plugin-api function insertViewImportMap
/// (docs/spec/plugin-processes.md, rule 4). The checks run in the order of that function, and the reasons are the texts of the
/// shared cases of packages/plugin-api/contract/view-page.json.
fn insert_view_import_map(page: Option<&str>, import_map: Option<&str>) -> Result<String, String> {
    let page = page.ok_or("view page is missing")?;
    let import_map = import_map.ok_or("the view import map is not set")?;
    let Some(doctype) = VIEW_PAGE_DOCTYPE.find(page) else {
        return Err("view page has no doctype at its start".into());
    };
    if VIEW_PAGE_IMPORT_MAP.is_match(page) {
        return Err("view page has an import map".into());
    }
    if import_map.is_empty() {
        return Err("the view import map is empty".into());
    }
    if VIEW_PAGE_SCRIPT_END.is_match(import_map) {
        return Err("import map text ends a script element".into());
    }
    let end = doctype.end();
    Ok(format!(
        r#"{}<script type="importmap">{import_map}</script>{}"#,
        &page[..end],
        &page[end..]
    ))
}

/// The response to a request: its status, its reason, its headers and its content.
struct ResourceAnswer {
    status: i32,
    reason: &'static str,
    headers: Vec<String>,
    content: Option<IStream>,
}

impl ResourceAnswer {
    fn bare(status: i32, reason: &'static str) -> Self {
        Self {
            status,
            reason,
            headers: Vec::new(),
            content: None,
        }
    }
}

/// path with its percent escapes decoded, or path itself when an escape is not valid.
fn decoded_path(path: &str) -> String {
    // default: a path whose escape is not valid is its own text, as the Go region reads it.
    percent_decoded(path).unwrap_or_else(|| path.to_string())
}

/// path with its percent escapes decoded, or none when an escape is not valid or the bytes are not UTF-8.
fn percent_decoded(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let digits = bytes.get(index + 1..index + 3)?;
            let text = std::str::from_utf8(digits).ok()?;
            decoded.push(u8::from_str_radix(text, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// Writes the refusal of a request of a plugin file to the application log and answers it with 404.
fn not_found(address: &str) -> ResourceAnswer {
    log_error("document view", format!("plugin file not found: {address}"));
    ResourceAnswer::bare(404, "Not Found")
}

/// Answers data with its content type, its length and the further headers.
fn bytes_answer(data: &[u8], kind: &str, headers: Vec<String>) -> ResourceAnswer {
    // SHCreateMemStream copies the bytes into the stream, and answers no stream at a failure.
    let Some(stream) = (unsafe { SHCreateMemStream(Some(data)) }) else {
        report_region(format!(
            "SHCreateMemStream of {} bytes returned no stream",
            data.len()
        ));
        return ResourceAnswer::bare(500, "Internal Server Error");
    };
    let mut all = vec![
        format!("Content-Type: {kind}"),
        format!("Content-Length: {}", data.len()),
    ];
    all.extend(headers);
    ResourceAnswer {
        status: 200,
        reason: "OK",
        headers: all,
        content: Some(stream),
    }
}

impl Region {
    /// Answers a request of the web view at a local host; a request of another address gets no response.
    fn resource_requested(&self, args: &ICoreWebView2WebResourceRequestedEventArgs) {
        let request = match unsafe { args.Request() } {
            Ok(request) => request,
            Err(failure) => return report_region(result_error("get_Request", &failure)),
        };
        let address = match read_text("get_Uri", |text| unsafe { request.Uri(text) }) {
            Ok(address) => address,
            Err(failure) => return report_region(failure),
        };
        let (owner, path) = owner_of_request(&address);
        // silent: an address that names no owner at a local host is a request of the network, which the web view sends itself.
        if owner.is_empty() {
            return;
        }
        let answer = self.answer(&address, &owner, &path);
        if let Err(failure) = self.respond(args, answer) {
            report_region(format!("the response to {address}: {failure}"));
        }
    }

    /// The answer to the request of address at the local host of owner with its path: the core root of a view or a file of the
    /// plugin.
    fn answer(&self, address: &str, owner: &str, path: &str) -> ResourceAnswer {
        let view = self.options.channel.is_some();
        if view && owner == CORE_HOST {
            return self.answer_core(path);
        }
        let Some(file) = self.plugin_file(owner, path) else {
            return not_found(address);
        };
        let size = match std::fs::metadata(&file) {
            Ok(metadata) if metadata.is_file() => metadata.len(),
            _ => {
                // silent: WebView2 requests the default icon of a page that declares none on its own, a request that no page made.
                if path == DEFAULT_ICON_PATH {
                    return ResourceAnswer::bare(404, "Not Found");
                }
                return not_found(address);
            }
        };
        if view && decoded_path(path) == self.inner.borrow().view_page {
            return answer_view_page(address, &file);
        }
        let name = HSTRING::from(file.as_os_str());
        match unsafe { SHCreateStreamOnFileEx(&name, STREAM_READ_SHARED, 0, false, None) } {
            Ok(stream) => ResourceAnswer {
                status: 200,
                reason: "OK",
                headers: vec![
                    format!("Content-Type: {}", plugin_file_type(&file)),
                    format!("Content-Length: {size}"),
                ],
                content: Some(stream),
            },
            Err(failure) => {
                log_error(
                    "document view",
                    format!(
                        "plugin file {address} is not read: {}",
                        result_error("SHCreateStreamOnFileEx", &failure)
                    ),
                );
                not_found(address)
            }
        }
    }

    /// The file of the plugin of the region at path, and none for a request of another owner, a region without a folder, a path
    /// that is not valid, and a path with an empty, . or .. segment, or a segment that holds \ or :, which Windows reads as a path
    /// separator or a volume name.
    fn plugin_file(&self, owner: &str, path: &str) -> Option<PathBuf> {
        if owner != self.options.plugin || self.options.folder.is_empty() {
            return None;
        }
        let decoded = percent_decoded(path.strip_prefix('/')?)?;
        let mut file = PathBuf::from(&self.options.folder);
        for segment in decoded.split('/') {
            if segment.is_empty()
                || segment == "."
                || segment == ".."
                || segment.contains(['\\', ':', '\0'])
            {
                return None;
            }
            file.push(segment);
        }
        Some(file)
    }

    /// Answers a request of a view for the core root with the resolver of the application. A served file carries the origin of the
    /// view in Access-Control-Allow-Origin; a refused path answers 404 without it, and the resolver records the refusal.
    fn answer_core(&self, path: &str) -> ResourceAnswer {
        let Some(resolve) = CORE_ROOT.get() else {
            return ResourceAnswer::bare(404, "Not Found");
        };
        let Some(file) = resolve(&self.options.plugin, &decoded_path(path)) else {
            return ResourceAnswer::bare(404, "Not Found");
        };
        let origin = format!(
            "{LOCAL_HOST_SCHEME}{LOCAL_HOST_START}{}{LOCAL_HOST_END}",
            self.options.plugin
        );
        bytes_answer(
            &file.data,
            file.content_type,
            vec![format!("Access-Control-Allow-Origin: {origin}")],
        )
    }

    /// Gives answer to the request of args with a response of the environment of the region.
    fn respond(
        &self,
        args: &ICoreWebView2WebResourceRequestedEventArgs,
        answer: ResourceAnswer,
    ) -> Result<(), String> {
        let environment = self
            .inner
            .borrow()
            .environment
            .clone()
            .ok_or("the document region has no environment")?;
        let reason = HSTRING::from(answer.reason);
        let headers = HSTRING::from(answer.headers.join("\r\n"));
        let response = unsafe {
            environment.CreateWebResourceResponse(
                answer.content.as_ref(),
                answer.status,
                &reason,
                &headers,
            )
        }
        .map_err(|e| result_error("CreateWebResourceResponse", &e))?;
        unsafe { args.SetResponse(&response) }.map_err(|e| result_error("put_Response", &e))
    }
}

/// Answers the page of a view with the view import map after its doctype. A page that is not read, is not UTF-8 or that the
/// insertion refuses answers 500 with a record that names its address and the reason.
fn answer_view_page(address: &str, file: &Path) -> ResourceAnswer {
    let refused = |reason: String| {
        log_error("document view", format!("view page {address}: {reason}"));
        ResourceAnswer::bare(500, "Internal Server Error")
    };
    let read = match std::fs::read(file) {
        Ok(read) => read,
        Err(failure) => return refused(failure.to_string()),
    };
    let Ok(html) = String::from_utf8(read) else {
        return refused("view page is not UTF-8".into());
    };
    let import_map = VIEW_IMPORT_MAP
        .lock()
        // default: a lock that a panicking thread poisoned still holds the map; the panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let (page, import_map) = match insert_view_import_map(Some(&html), import_map.as_deref()) {
        Ok(page) => (page, import_map),
        Err(reason) => return refused(reason),
    };
    let Some(import_map) = import_map else {
        return refused("the view import map is not set".into());
    };
    let digest = Sha256::digest(import_map.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    log_info(
        "document view",
        format!("view page {address} holds the import map sha256 {hex}"),
    );
    bytes_answer(page.as_bytes(), "text/html", Vec::new())
}

#[cfg(test)]
#[path = "document_test.rs"]
mod tests;
