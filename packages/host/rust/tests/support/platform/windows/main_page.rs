//! The main page of a test window is the WebView2 that a framework gives its window: the support creates it as wry creates its own and
//! registers it with the platform as the main web view of the window, as the native test interface of the Go host tests does
//! (packages/host/go/tests/platform/windows/main_page.go). Every main page of the process shares one WebView2 environment, and a
//! holder controller in a hidden window of the support keeps its browser process from the creation of the environment to
//! end_native_test: WebView2 ends a browser process 6 to 8 seconds after its last controller closed, and a page that comes meanwhile
//! starts a second browser process. The end waits for each browser process that ran a page. WebView2 belongs to the thread that
//! created its environment, the main thread, which runs its completions in the messages that the waits of this module dispatch.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_ERROR_STATUS, CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2,
    ICoreWebView2Controller, ICoreWebView2Environment,
};
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    NavigationCompletedEventHandler,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, RECT, WAIT_OBJECT_0};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetClientRect, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    QS_ALLINPUT, TranslateMessage, WS_POPUP,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR};

use soksak_host::platform;

/// The bound of the wait for the load of a main page and for the end of a browser process of WebView2, so a WebView2 that never
/// answers fails the test with its reason.
const BOUND: Duration = Duration::from_secs(30);

/// The WebView2 of the main page of one window, or of the holder of the browser process.
struct Page {
    controller: ICoreWebView2Controller,
    core: ICoreWebView2,
}

/// The WebView2 state of the support, which the main thread alone reads and writes.
#[derive(Default)]
struct State {
    /// The user data folder of the environment, a temporary folder of the test process.
    folder: Option<PathBuf>,
    environment: Option<ICoreWebView2Environment>,
    /// A handle of each browser process that ran a page, which end_native_test waits for.
    browsers: HashMap<u32, HANDLE>,
    /// The holder of the browser process and its hidden window.
    holder: Option<(HWND, Page)>,
    /// The main page of each window.
    pages: HashMap<isize, Page>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// The folder of the page fixtures of the native test interface of Windows, which the Go host tests keep.
fn fixtures_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../go/tests/platform/windows/fixtures")
}

/// Runs the messages of the main thread until slot holds an answer or the bound passed, and takes the answer.
fn wait_for<T>(slot: &Rc<RefCell<Option<T>>>, what: &str) -> Result<T, String> {
    let start = Instant::now();
    loop {
        if let Some(answer) = slot.borrow_mut().take() {
            return Ok(answer);
        }
        let Some(rest) = BOUND.checked_sub(start.elapsed()) else {
            return Err(format!("{what} did not end within {BOUND:?}"));
        };
        pump(rest);
    }
}

/// Waits for the next message of the main thread for at most rest and dispatches every message that it holds.
pub(super) fn pump(rest: Duration) {
    // SAFETY: the wait returns at the next message of the thread or after the rest of the time.
    unsafe { MsgWaitForMultipleObjects(None, false, rest.as_millis() as u32, QS_ALLINPUT) };
    let mut message = MSG::default();
    // SAFETY: message receives each message of the thread, which the loop dispatches to its window.
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        // default: the answer of TranslateMessage tells only whether the message was a key that gave a character.
        let _translated = unsafe { TranslateMessage(&message) };
        // SAFETY: the message came from PeekMessageW of this thread.
        unsafe { DispatchMessageW(&message) };
    }
}

/// The shared environment, created at the first call with the holder of its browser process.
fn environment() -> Result<ICoreWebView2Environment, String> {
    if let Some(environment) = STATE.with(|state| state.borrow().environment.clone()) {
        return Ok(environment);
    }
    // WebView2 runs in a single-threaded apartment of the thread that creates it, as a framework initializes COM on its UI thread. A
    // thread that holds that apartment already answers S_FALSE, which is no error.
    // SAFETY: the main thread initializes its apartment for the life of the process.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(|error| format!("the COM apartment of the main thread: {error}"))?;
    let folder = std::env::temp_dir().join(format!("soksak-test-webview2-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|error| {
        format!(
            "the user data folder of WebView2 {}: {error}",
            folder.display()
        )
    })?;
    STATE.with(|state| state.borrow_mut().folder = Some(folder.clone()));
    let slot = Rc::new(RefCell::new(None));
    let answer = slot.clone();
    let completed = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |result, environment| {
            *answer.borrow_mut() = Some(result.map(|()| environment));
            Ok(())
        },
    ));
    let data = HSTRING::from(folder.as_os_str());
    // SAFETY: the folder and the handler outlive the call, which keeps its own reference to the handler.
    unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, None, &completed) }
        .map_err(|error| format!("the WebView2 environment was not created: {error}"))?;
    let environment = wait_for(&slot, "the creation of the WebView2 environment")?
        .map_err(|error| format!("the WebView2 environment was not created: {error}"))?
        .ok_or("the WebView2 environment was not created: no environment")?;
    STATE.with(|state| state.borrow_mut().environment = Some(environment.clone()));
    let window = super::window::create(1.0, 1.0, WS_POPUP, false).map_err(|error| {
        format!("the window of the holder of the WebView2 browser process: {error}")
    })?;
    let holder = create_page(&environment, window)
        .map_err(|error| format!("the holder of the WebView2 browser process: {error}"));
    match holder {
        Ok(holder) => STATE.with(|state| state.borrow_mut().holder = Some((window, holder))),
        Err(error) => {
            return Err(match super::window::destroy(window) {
                Ok(()) => error,
                Err(destroyed) => format!("{error}; {destroyed}"),
            });
        }
    }
    Ok(environment)
}

/// Creates a controller in window and keeps a handle of its browser process.
fn create_page(environment: &ICoreWebView2Environment, window: HWND) -> Result<Page, String> {
    let slot = Rc::new(RefCell::new(None));
    let answer = slot.clone();
    let completed = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            *answer.borrow_mut() = Some(result.map(|()| controller));
            Ok(())
        },
    ));
    // SAFETY: the window belongs to the main thread, and the handler outlives the call, which keeps its own reference.
    unsafe { environment.CreateCoreWebView2Controller(window, &completed) }
        .map_err(|error| format!("CreateCoreWebView2Controller: {error}"))?;
    let controller = wait_for(&slot, "the creation of the controller")?
        .map_err(|error| format!("the controller was not created: {error}"))?
        .ok_or("the controller was not created: no controller")?;
    let core = (|| {
        // SAFETY: the controller is valid until its close.
        let core = unsafe { controller.CoreWebView2() }
            .map_err(|error| format!("get_CoreWebView2: {error}"))?;
        let mut browser = 0u32;
        // SAFETY: the identifier is a u32 that the call fills.
        unsafe { core.BrowserProcessId(&mut browser) }
            .map_err(|error| format!("get_BrowserProcessId: {error}"))?;
        let known = STATE.with(|state| state.borrow().browsers.contains_key(&browser));
        if !known {
            // The handle is opened while the page runs in the process, so the process exists and its identifier names no later
            // process.
            // SAFETY: the call opens a handle of a running process.
            let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, browser) }
                .map_err(|error| format!("the browser process {browser} of WebView2: {error}"))?;
            STATE.with(|state| state.borrow_mut().browsers.insert(browser, process));
        }
        Ok(core)
    })();
    match core {
        Ok(core) => Ok(Page { controller, core }),
        Err(error) => Err(match close_controller(&controller) {
            Ok(()) => error,
            Err(closed) => format!("{error}; {closed}"),
        }),
    }
}

/// Closes a controller.
fn close_controller(controller: &ICoreWebView2Controller) -> Result<(), String> {
    // SAFETY: the controller is valid until this close.
    unsafe { controller.Close() }.map_err(|error| format!("Close: {error}"))
}

/// Sets the bounds of the controller of a page to the client area of window, in pixels, the bounds mode of a new controller.
fn fill(window: HWND, page: &Page) -> Result<(), String> {
    let mut client = RECT::default();
    // SAFETY: the client receives the client area of a window of the main thread.
    unsafe { GetClientRect(window, &mut client) }
        .map_err(|error| format!("GetClientRect {:#x}: {error}", window.0 as usize))?;
    // SAFETY: the controller is valid until its close.
    unsafe { page.controller.SetBounds(client) }.map_err(|error| format!("put_Bounds: {error}"))
}

/// Makes the main page of window follow a change of the size of its client area, as the framework does at WM_SIZE. It runs in the
/// window procedure of the test windows, on the main thread.
pub(super) fn resize(window: HWND) {
    let failed = STATE.with(|state| {
        let Ok(state) = state.try_borrow() else {
            // The page of the window is being created or closed in a call that holds the state, which fills its bounds itself.
            return None;
        };
        state
            .pages
            .get(&(window.0 as isize))
            .and_then(|page| fill(window, page).err())
    });
    if let Some(error) = failed {
        eprintln!(
            "the main page of the native test window {:#x} did not follow its size: {error}",
            window.0 as usize
        );
    }
}

/// Gives window the main web view that a framework gives its window: a WebView2 that fills the client area and has loaded the page
/// fixture of the native test interface of Windows, named by its file name, registered as the main web view of the window. It runs
/// on the main thread and returns the address of the controller, the main web view that the platform of Windows names.
pub fn open(window: HWND, fixture: &str) -> Result<usize, String> {
    let path = fixtures_folder().join(fixture);
    let path = path
        .canonicalize()
        .map_err(|error| format!("the page fixture {fixture}: {error}"))?;
    let shown = path.display().to_string();
    // A canonical path of Windows starts with the verbatim prefix, which a file URL does not hold.
    let address = format!(
        "file:///{}",
        shown.trim_start_matches(r"\\?\").replace('\\', "/")
    );
    if STATE.with(|state| state.borrow().pages.contains_key(&(window.0 as isize))) {
        return Err(format!(
            "the window {:#x} has a main page already",
            window.0 as usize
        ));
    }
    let environment = environment()?;
    let page = create_page(&environment, window)?;
    let loaded = (|| {
        fill(window, &page)?;
        let slot = Rc::new(RefCell::new(None));
        let answer = slot.clone();
        let completed = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            let ended = match args {
                None => Err("the navigation ended without its arguments".to_string()),
                Some(args) => {
                    let mut success = BOOL::default();
                    let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    // SAFETY: the arguments are valid during the event, and the calls fill the values.
                    unsafe { args.IsSuccess(&mut success) }
                        .map_err(|error| format!("get_IsSuccess: {error}"))
                        .and_then(|()| {
                            if success.as_bool() {
                                return Ok(());
                            }
                            unsafe { args.WebErrorStatus(&mut status) }
                                .map_err(|error| format!("get_WebErrorStatus: {error}"))?;
                            Err(format!("the web error status {}", status.0))
                        })
                }
            };
            // The first navigation ends the wait; a later one changes nothing.
            if answer.borrow().is_none() {
                *answer.borrow_mut() = Some(ended);
            }
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: the core is valid until the close of its controller, and the handler outlives the subscription.
        unsafe { page.core.add_NavigationCompleted(&completed, &mut token) }
            .map_err(|error| format!("add_NavigationCompleted: {error}"))?;
        let navigated = (|| {
            // SAFETY: the address outlives the call.
            unsafe { page.core.Navigate(&HSTRING::from(address.as_str())) }
                .map_err(|error| format!("Navigate {address}: {error}"))?;
            wait_for(&slot, &format!("the load of the main page {fixture}"))?
                .map_err(|error| format!("the navigation to {address} failed: {error}"))
        })();
        // SAFETY: the token names the subscription of this call.
        let removed = unsafe { page.core.remove_NavigationCompleted(token) }
            .map_err(|error| format!("remove_NavigationCompleted: {error}"));
        navigated.and(removed)
    })();
    if let Err(error) = loaded {
        return Err(match close_controller(&page.controller) {
            Ok(()) => {
                format!("the main page {fixture} of the native test window did not load: {error}")
            }
            Err(closed) => format!(
                "the main page {fixture} of the native test window did not load: {error}; {closed}"
            ),
        });
    }
    let main = page.controller.as_raw() as usize;
    STATE.with(|state| state.borrow_mut().pages.insert(window.0 as isize, page));
    let registered =
        platform::current().and_then(|system| system.set_main_webview(window.0 as usize, main));
    if let Err(error) = registered {
        return Err(match close(window) {
            Ok(()) => {
                format!("the main web view of the native test window was not registered: {error}")
            }
            Err(closed) => format!(
                "the main web view of the native test window was not registered: {error}; {closed}"
            ),
        });
    }
    Ok(main)
}

/// The address of the ICoreWebView2 of the main page of window, null for a window without a main page. The page holds the object
/// until it closes.
pub fn core_of(window: HWND) -> *mut std::ffi::c_void {
    STATE.with(|state| {
        state
            .borrow()
            .pages
            .get(&(window.0 as isize))
            .map_or(std::ptr::null_mut(), |page| page.core.as_raw())
    })
}

/// Ends the main page of window, when it has one: its controller closes. It runs on the main thread before the window is destroyed.
pub fn close(window: HWND) -> Result<(), String> {
    let page = STATE.with(|state| state.borrow_mut().pages.remove(&(window.0 as isize)));
    match page {
        Some(page) => close_controller(&page.controller),
        None => Ok(()),
    }
}

/// Releases the shared environment once every main page closed, waits until each browser process that ran a page ended, so no
/// process of WebView2 outlives the test process, and removes the user data folder. It runs on the main thread.
pub fn end() -> Result<(), String> {
    let open = STATE.with(|state| state.borrow().pages.len());
    if open != 0 {
        return Err(format!("{open} main pages are still open"));
    }
    let (holder, environment, browsers, folder) = STATE.with(|state| {
        let mut state = state.borrow_mut();
        (
            state.holder.take(),
            state.environment.take(),
            std::mem::take(&mut state.browsers),
            state.folder.take(),
        )
    });
    let mut failures = Vec::new();
    if let Some((window, page)) = holder {
        if let Err(error) = close_controller(&page.controller) {
            failures.push(format!("the holder of the browser process: {error}"));
        }
        drop(page);
        if let Err(error) = super::window::destroy(window) {
            failures.push(error);
        }
    }
    drop(environment);
    // The wait runs once for each test process, after the holder closed: WebView2 ends a browser process 6 to 8 seconds after its
    // last controller closed. The messages of the main thread run meanwhile, so the close of the controllers completes.
    for (browser, process) in browsers {
        let start = Instant::now();
        loop {
            // SAFETY: the handle is open until the close below.
            if unsafe { WaitForSingleObject(process, 0) } == WAIT_OBJECT_0 {
                break;
            }
            let Some(rest) = BOUND.checked_sub(start.elapsed()) else {
                failures.push(format!(
                    "the browser process {browser} of WebView2 did not end within {BOUND:?}"
                ));
                break;
            };
            pump(rest.min(Duration::from_millis(50)));
        }
        // SAFETY: the handle was opened by create_page and is closed once.
        if let Err(error) = unsafe { CloseHandle(process) } {
            failures.push(format!(
                "the handle of the browser process {browser}: {error}"
            ));
        }
    }
    if failures.is_empty()
        && let Some(folder) = folder
    {
        std::fs::remove_dir_all(&folder).map_err(|error| {
            format!(
                "the user data folder of WebView2 {}: {error}",
                folder.display()
            )
        })?;
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}
