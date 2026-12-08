use super::*;

use ::windows::Win32::Foundation::{
    CloseHandle, E_INVALIDARG, HANDLE, HWND, RECT, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use ::windows::Win32::Graphics::Dwm::{
    DWM_CLOAKED_APP, DWMWA_CLOAKED, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DwmGetWindowAttribute,
};
use ::windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
    SetThreadExecutionState,
};
use ::windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId, ReleaseMutex};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, IsWindow, IsWindowVisible,
    MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, SW_SHOWNOACTIVATE,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW,
};
use ::windows::core::{PCWSTR, w};

use std::io::Write;
use std::marker::PhantomData;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use webview2_com::NavigationCompletedEventHandler;

use crate::platform::Handle;
use crate::platform::windows::webview::set_main;
use crate::platform::windows::webview::tests::TestWebview;

/// The name of the desktop lock of the Windows tests of both hosts, a mutex of the session that the Go tests take under the same name.
const DESKTOP_LOCK: PCWSTR = w!(r"Local\soksak-windows-desktop-tests");

/// The time after which a test that waits for the desktop lock writes again which test of this process holds it. No event announces
/// that a wait is long, so the wait wakes at this interval only to write that line; it ends only when the lock is free.
const LOCK_REPORT: Duration = Duration::from_secs(60);

/// The name of the test of this process that holds the desktop lock, which a test that waits long names.
static HOLDER: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The hold of the desktop lock by a test. The windows, the foreground window, the keyboard focus, the cursor and the input of the
/// system belong to the one desktop of the session, so a test that shows a window, moves the foreground or the focus, sends input or
/// captures a window on the screen changes what another such test reads; each of them holds the lock, so they run one at a time in a
/// process and across the test processes of the Go and the Rust host. The lock is a mutex, which only the thread that took it
/// releases, so the hold is not Send: its drop runs on that thread, and a release that fails fails the test. The thread requires the
/// display and the system from the hold to the release (AWAKE), so neither the screen saver nor the lock of an idle session starts
/// during a run (docs/spec/verification.md#windows-desktop-lock).
pub(in crate::platform) struct DesktopHold {
    lock: HANDLE,
    thread: u32,
    _owner_thread: PhantomData<*const ()>,
}

impl Drop for DesktopHold {
    fn drop(&mut self) {
        *lock_holder() = None;
        let mut failures = Vec::new();
        let thread = unsafe { GetCurrentThreadId() };
        if thread != self.thread {
            failures.push(format!(
                "the desktop lock that thread {} took is released on thread {thread}",
                self.thread
            ));
        }
        // SetThreadExecutionState answers 0 when it fails and the previous state otherwise.
        if unsafe { SetThreadExecutionState(ES_CONTINUOUS) }.0 == 0 {
            failures.push(format!(
                "the execution state of the holder of the desktop lock was not cleared: {}",
                ::windows::core::Error::from_thread()
            ));
        }
        if let Err(failure) = unsafe { ReleaseMutex(self.lock) } {
            failures.push(format!("the desktop lock was not released: {failure}"));
        }
        if let Err(failure) = unsafe { CloseHandle(self.lock) } {
            failures.push(format!("the desktop lock was not closed: {failure}"));
        }
        if failures.is_empty() {
            return;
        }
        // A test that already fails unwinds through this drop, and a second panic would abort the run, so its failure is written.
        if std::thread::panicking() {
            eprintln!("{}", failures.join("; "));
        } else {
            panic!("{}", failures.join("; "));
        }
    }
}

/// The holder of the desktop lock in this process.
fn lock_holder() -> std::sync::MutexGuard<'static, Option<String>> {
    // default: a test that panicked while it held the name left a valid name or none.
    HOLDER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Takes the desktop lock for the test on this thread. The thread handles its messages while it waits, so a thread that owns a window
/// answers the messages that the holder of the lock sends to it. A lock that an ended test process left is taken over
/// (WAIT_ABANDONED), because the desktop holds no state of the lock.
pub(in crate::platform) fn hold_desktop() -> DesktopHold {
    let lock = unsafe { CreateMutexW(None, false, DESKTOP_LOCK) }.expect("the desktop lock");
    let test = std::thread::current()
        .name()
        // default: a thread without a name is named by its identifier in the line of a long wait.
        .map_or_else(
            || format!("{:?}", std::thread::current().id()),
            str::to_string,
        );
    let began = Instant::now();
    loop {
        let waited = unsafe {
            MsgWaitForMultipleObjects(
                Some(&[lock]),
                false,
                LOCK_REPORT.as_millis() as u32,
                QS_ALLINPUT,
            )
        };
        if waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED {
            break;
        }
        if waited.0 == WAIT_OBJECT_0.0 + 1 {
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                let _translated = unsafe { TranslateMessage(&message) };
                unsafe { DispatchMessageW(&message) };
            }
            continue;
        }
        assert_eq!(
            waited,
            WAIT_TIMEOUT,
            "the wait for the desktop lock answered {:#x}: {}",
            waited.0,
            ::windows::core::Error::from_thread()
        );
        // default: a lock that no test of this process holds is held by another test process.
        let holder = lock_holder()
            .clone()
            .unwrap_or_else(|| "a test of another process".to_string());
        // The line goes to the standard error of the process, not to the output of the test that the harness keeps until the test ends.
        writeln!(
            std::io::stderr(),
            "{test} has waited {} s for the desktop lock, which {holder} holds",
            began.elapsed().as_secs()
        )
        .expect("the line of a long wait for the desktop lock was not written");
    }
    *lock_holder() = Some(test);
    let hold = DesktopHold {
        lock,
        thread: unsafe { GetCurrentThreadId() },
        _owner_thread: PhantomData,
    };
    // A failed set fails the test, whose unwind drops the hold and so releases the lock.
    assert_ne!(
        unsafe { SetThreadExecutionState(AWAKE) }.0,
        0,
        "the holder of the desktop lock did not require the display and the system: {}",
        ::windows::core::Error::from_thread()
    );
    hold
}

/// A hidden top-level window that a test creates on its thread and that ends with the test.
pub(in crate::platform) struct TestWindow(pub(in crate::platform) HWND);

impl TestWindow {
    pub(in crate::platform) fn new() -> Self {
        // The system registers the class STATIC for every process, so the test registers no class of its own.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("soksak test window"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                640,
                480,
                None,
                None,
                None,
                None,
            )
        }
        .expect("the test window was not created");
        Self(window)
    }

    /// A child window of parent, as the container child window in which wry creates the controller of its web view.
    pub(in crate::platform) fn child_of(parent: &TestWindow) -> Self {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("soksak test container"),
                WS_CHILD | WS_CLIPCHILDREN,
                0,
                0,
                320,
                200,
                Some(parent.0),
                None,
                None,
                None,
            )
        }
        .expect("the test container window was not created");
        Self(window)
    }

    pub(in crate::platform) fn handle(&self) -> Handle {
        self.0.0 as Handle
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // A test that destroyed its window already leaves nothing to destroy.
        if unsafe { IsWindow(Some(self.0)) }.as_bool() {
            unsafe { DestroyWindow(self.0) }.expect("the test window was not destroyed");
        }
    }
}

/// The execution state that the holder of the desktop lock requires (docs/spec/verification.md#windows-desktop-lock).
const AWAKE: EXECUTION_STATE =
    EXECUTION_STATE(ES_CONTINUOUS.0 | ES_DISPLAY_REQUIRED.0 | ES_SYSTEM_REQUIRED.0);

// The holder of the desktop lock requires the display and the system until its release, so neither the screen saver nor the lock of
// an idle session starts during a run. SetThreadExecutionState answers the state of the thread before the call, so a call with the
// state that the test expects reads that state and leaves it.
#[test]
fn the_holder_of_the_desktop_lock_keeps_the_display_and_the_system_awake() {
    let desktop = hold_desktop();
    let held = unsafe { SetThreadExecutionState(AWAKE) };
    assert_eq!(
        held, AWAKE,
        "the execution state while the desktop lock is held"
    );
    drop(desktop);
    let released = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    assert_eq!(
        released, ES_CONTINUOUS,
        "the execution state after the desktop lock was released"
    );
}

// contract: platform.windows.window.resize-animation-needs-no-process-setting
#[test]
fn the_instant_resize_changes_nothing_for_the_process() {
    let _desktop = hold_desktop();
    assert_eq!(instant_window_resize(), Ok(()));
}

// contract: platform.windows.window.preparation-turns-transitions-off
#[test]
fn the_preparation_turns_the_transitions_off_before_the_first_show() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    assert_eq!(prepare(window.handle()), Ok(()));
    assert!(!unsafe { IsWindowVisible(window.0) }.as_bool());
    // The desktop window manager accepts the attribute only from DwmSetWindowAttribute: DwmGetWindowAttribute refuses it with
    // E_INVALIDARG also after the set, so the accepted set is the state that the test reads.
    let mut value = 0i32;
    let read = unsafe {
        DwmGetWindowAttribute(
            window.0,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw mut value).cast(),
            std::mem::size_of::<i32>() as u32,
        )
    };
    assert_eq!(read.map_err(|e| e.code()), Err(E_INVALIDARG));
}

// contract: platform.windows.window.preparation-turns-transitions-off
#[test]
fn the_preparation_of_a_gone_window_names_the_hresult() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let gone = window.handle();
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    let failure = prepare(gone).expect_err("a destroyed window was prepared");
    assert!(
        failure.starts_with(
            "window preparation: DwmSetWindowAttribute(DWMWA_TRANSITIONS_FORCEDISABLED): "
        ),
        "{failure}"
    );
}

/// Reads whether the desktop window manager draws the caption of window in the dark colors, DWMWA_USE_IMMERSIVE_DARK_MODE: 1 for
/// the dark and 0 for the light colors.
pub(in crate::platform) fn dark_caption(window: HWND) -> i32 {
    let mut value = 0i32;
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw mut value).cast(),
            std::mem::size_of::<i32>() as u32,
        )
    }
    .expect("the caption colors of the test window were not read");
    value
}

// contract: platform.windows.webview.main-window-follows-the-appearance
#[test]
fn the_caption_follows_the_appearance() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    for dark in [true, false] {
        assert_eq!(set_dark_caption(window.handle(), dark), Ok(()));
        assert_eq!(dark_caption(window.0), i32::from(dark));
    }
}

// contract: platform.windows.webview.main-window-follows-the-appearance
#[test]
fn the_caption_of_a_gone_window_is_an_error() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let gone = window.handle();
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    let failure =
        set_dark_caption(gone, true).expect_err("the caption of a destroyed window was set");
    assert!(
        failure.starts_with("DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE): "),
        "{failure}"
    );
}

/// Reads the cloak state of window, DWMWA_CLOAKED: 0 for a window that is not cloaked.
pub(in crate::platform) fn cloaked(window: HWND) -> u32 {
    let mut value = 0u32;
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut value).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    }
    .expect("the cloak of the test window was not read");
    value
}

/// Shows window cloaked, so the test puts nothing on the screen while the window counts as shown.
fn show_cloaked(window: &TestWindow) {
    set_cloaked(window.handle(), true).expect("the test window was not cloaked");
    let _was_shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
#[test]
fn a_new_window_is_centered_in_the_work_area() {
    let _desktop = hold_desktop();
    let work = RECT {
        left: 100,
        top: 40,
        right: 2020,
        bottom: 1080,
    };
    assert_eq!(centered_origin(&work, 1200, 760), (460, 180));
    // A window higher than the work area keeps its top edge in the work area, so its caption stays in reach.
    let small = RECT {
        left: 0,
        top: 0,
        right: 800,
        bottom: 600,
    };
    assert_eq!(centered_origin(&small, 1000, 900), (-100, 0));
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
#[test]
fn a_new_window_takes_the_work_area_of_the_front_window() {
    let _desktop = hold_desktop();
    let front = TestWindow::new();
    show_cloaked(&front);
    let window = TestWindow::new();
    assert_eq!(place_new_window(window.handle()), Ok(()));
    assert!(!unsafe { IsWindowVisible(window.0) }.as_bool());
    let work = work_area(placement_monitor(Some(front.0))).expect("no work area");
    let frame = window_rect(window.0).expect("no frame");
    let origin = centered_origin(&work, frame.right - frame.left, frame.bottom - frame.top);
    assert_eq!((frame.left, frame.top), origin);
}

// contract: platform.windows.window.new-window-centers-on-the-front-window-monitor
#[test]
fn the_front_window_is_a_shown_window_of_this_process() {
    let _desktop = hold_desktop();
    let front = TestWindow::new();
    show_cloaked(&front);
    let hidden = TestWindow::new();
    let found = front_window(hidden.0)
        .expect("the windows were not enumerated")
        .expect("the process shows no window");
    assert_ne!(found, hidden.0);
    assert!(unsafe { IsWindowVisible(found) }.as_bool());
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn a_cloaked_window_is_cloaked_by_the_application() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    assert_eq!(set_cloaked(window.handle(), true), Ok(()));
    assert_eq!(cloaked(window.0), DWM_CLOAKED_APP);
    assert_eq!(set_cloaked(window.handle(), false), Ok(()));
    assert_eq!(cloaked(window.0), 0);
}

/// Loads a page in the web view and runs the messages of the test thread until the navigation completed.
pub(in crate::platform) fn load_page(view: &TestWebview) {
    let core = unsafe { view.0.CoreWebView2() }.expect("the test web view has no core");
    let (sent, completed) = mpsc::channel();
    let handler = NavigationCompletedEventHandler::create(Box::new(move |_, _| {
        // The test waits for one completion; a later one finds no receiver and changes nothing.
        let _received = sent.send(());
        Ok(())
    }));
    let mut token = 0i64;
    unsafe { core.add_NavigationCompleted(&handler, &mut token) }
        .expect("the test did not subscribe to the load");
    unsafe { core.NavigateToString(w!("<p>loaded</p>")) }.expect("the page did not start");
    webview2_com::wait_with_pump(completed).expect("the load did not complete");
    unsafe { core.remove_NavigationCompleted(token) }.expect("the subscription did not end");
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn the_reveal_waits_for_the_first_load_of_the_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    assert_eq!(reveal_after_load(window.handle()), Ok(()));
    assert_eq!(cloaked(window.0), DWM_CLOAKED_APP);
    // A second reveal while the first one waits changes nothing.
    assert_eq!(reveal_after_load(window.handle()), Ok(()));
    load_page(&main);
    assert_eq!(cloaked(window.0), 0);
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn a_reveal_after_the_first_load_hides_nothing() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    load_page(&main);
    assert_eq!(reveal_after_load(window.handle()), Ok(()));
    assert_eq!(cloaked(window.0), 0);
}

// contract: platform.windows.window.reveal-waits-for-the-first-load
#[test]
fn a_reveal_needs_a_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    assert_eq!(
        reveal_after_load(window.handle()),
        Err(format!(
            "window reveal: the window {:#x} has no web view",
            window.handle()
        ))
    );
}

// contract: platform.windows.window.handle-is-the-framework-hwnd
#[test]
fn the_handle_of_a_window_is_its_hwnd() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    assert_eq!(native_handle(window.0.0), Ok(window.handle()));
}

// contract: platform.windows.window.handle-is-the-framework-hwnd
#[test]
fn an_address_that_names_no_window_has_no_handle() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let gone = window.0.0;
    unsafe { DestroyWindow(window.0) }.expect("the test window was not destroyed");
    assert_eq!(
        native_handle(gone),
        Err(format!("native window handle: {gone:p} is no window"))
    );
    assert_eq!(
        native_handle(std::ptr::null_mut()),
        Err(format!(
            "native window handle: {:p} is no window",
            std::ptr::null_mut::<std::ffi::c_void>()
        ))
    );
}

/// Shows window on the screen fully transparent, so the window counts as on the screen while the test puts no visible picture there.
pub(in crate::platform) fn show_transparent(window: &TestWindow) {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_LAYERED,
    };
    let style = unsafe { GetWindowLongPtrW(window.0, GWL_EXSTYLE) };
    unsafe { SetWindowLongPtrW(window.0, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize) };
    unsafe { SetLayeredWindowAttributes(window.0, Default::default(), 0, LWA_ALPHA) }
        .expect("the test window was not made transparent");
    let _was_shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
}

// contract: platform.windows.window.on-screen-is-shown-uncloaked-and-unminimized
#[test]
fn a_window_is_on_the_screen_while_it_shows_uncloaked() {
    let _desktop = hold_desktop();
    let hidden = TestWindow::new();
    assert_eq!(window_on_screen(hidden.handle()), Ok(false));
    let window = TestWindow::new();
    show_transparent(&window);
    assert_eq!(window_on_screen(window.handle()), Ok(true));
    set_cloaked(window.handle(), true).expect("the test window was not cloaked");
    assert_eq!(window_on_screen(window.handle()), Ok(false));
    let gone = window.handle();
    drop(window);
    assert_eq!(
        window_on_screen(gone),
        Err(format!("window on screen: the window {gone:#x} is gone"))
    );
}

/// Reads the facts of window in their two parts.
fn read_facts(window: &TestWindow) -> Value {
    let read = window_facts_begin(window.handle()).expect("the facts were not begun");
    window_facts_finish(read).expect("the facts were not finished")
}

// contract: platform.windows.window.facts-read-the-window
#[test]
fn the_facts_read_the_frame_the_states_and_the_order_of_the_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    show_transparent(&window);
    let facts = read_facts(&window);
    let frame = window_rect(window.0).expect("no frame");
    assert_eq!(
        facts["frame"],
        json!({"x": frame.left, "y": frame.top, "width": frame.right - frame.left, "height": frame.bottom - frame.top})
    );
    let (width, height) = content_size(window.0).expect("no content");
    assert_eq!(facts["content"], json!({"width": width, "height": height}));
    let order = &facts["order"];
    assert!(order["count"].as_u64() >= Some(1), "order {order}");
    assert!(
        order["index"].as_u64() < order["count"].as_u64(),
        "order {order}"
    );
    assert_eq!(facts["occluded"], false);
    assert!(facts["display"].is_u64());
    assert_eq!(facts["sheet"], Value::Null);
    assert_eq!(facts["cursor"], Value::Null);
    assert_eq!(
        facts["activationObservation"],
        json!({"registered": false, "count": "0"})
    );
    assert_eq!(facts["webviews"], json!([]));
    assert_eq!(facts["appDomWebviews"], 0);
    assert_eq!(facts["children"], 0);
    // A window without a main web view has no page process.
    assert_eq!(facts["pageProcess"], 0);
    // No surface host holds the focus of a Windows window.
    assert_eq!(facts["responder"]["surface"], 0);
}

// contract: platform.windows.window.facts-read-the-window
#[test]
fn the_facts_list_the_main_web_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    let facts = read_facts(&window);
    assert_eq!(facts["main"], main.id() as u64);
    assert_eq!(facts["appDomWebviews"], 1);
    assert_eq!(facts["webviews"][0]["view"], main.id() as u64);
    assert_eq!(facts["webviews"][0]["main"], true);
    assert_eq!(facts["webviews"][0]["document"], false);
}

/// The renderer processes of the WebView2 environment of view, which GetProcessInfos of the environment lists with their kind.
fn renderer_processes(view: &TestWebview) -> Vec<u64> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_KIND, COREWEBVIEW2_PROCESS_KIND_RENDERER, ICoreWebView2_2,
        ICoreWebView2Environment8,
    };
    let processes = unsafe {
        view.0
            .CoreWebView2()
            .and_then(|core| core.cast::<ICoreWebView2_2>())
            .and_then(|core| core.Environment())
            .and_then(|environment| environment.cast::<ICoreWebView2Environment8>())
            .and_then(|environment| environment.GetProcessInfos())
    }
    .expect("the processes of the environment were not listed");
    let mut count = 0u32;
    unsafe { processes.Count(&mut count) }.expect("the processes were not counted");
    let mut renderers = Vec::new();
    for index in 0..count {
        let process = unsafe { processes.GetValueAtIndex(index) }.expect("no process");
        let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
        unsafe { process.Kind(&mut kind) }.expect("no process kind");
        let mut pid = 0i32;
        unsafe { process.ProcessId(&mut pid) }.expect("no process id");
        if kind == COREWEBVIEW2_PROCESS_KIND_RENDERER {
            renderers.push(u64::try_from(pid).expect("a negative process id"));
        }
    }
    renderers
}

// contract: platform.windows.window.facts-read-the-window
#[test]
fn the_page_process_is_the_renderer_of_the_main_page() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let main = TestWebview::new(&window);
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    load_page(&main);
    let named = || {
        let process = read_facts(&window)["pageProcess"].as_u64();
        process.is_some_and(|process| process != 0 && renderer_processes(&main).contains(&process))
    };
    assert!(
        run_messages_until(named),
        "the facts name no renderer of the main page: {}",
        read_facts(&window)["pageProcess"]
    );
}

// contract: platform.windows.window.facts-read-the-window
#[test]
fn a_window_off_the_screen_has_no_order() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let facts = read_facts(&window);
    assert_eq!(facts["order"], Value::Null);
    assert_eq!(facts["occluded"], true);
    let gone = window.handle();
    drop(window);
    assert_eq!(
        window_facts_begin(gone).err(),
        Some(format!("window state: the window {gone:#x} is gone"))
    );
    assert_eq!(
        window_facts_finish(WindowFactsRead { read: 0, order: 0 }).err(),
        Some("window state: there is no read of the window facts to finish".to_string())
    );
}

// A screen saver, the lock screen or a secure desktop takes the input from the desktop of the logon, and while it does GetCursorPos
// refuses the position with E_ACCESSDENIED on every thread of that desktop. No test switches the input desktop, so the test gives the
// reader of the facts the refusal and the desktops that it reads: the pointer is unknown with the input desktop that took the input,
// and a refusal on the desktop of the window stays an error.
// contract: platform.windows.window.pointer-unknown-while-another-desktop-takes-the-input
#[test]
fn the_pointer_is_unknown_while_another_desktop_takes_the_input() {
    let denied = "Access is denied. (0x80070005)";
    let own = Ok("Default".to_string());
    assert_eq!(
        refused_pointer(denied, &own, &Ok("Screen-saver".to_string())),
        Ok(
            json!({"unknown": "the input desktop is \"Screen-saver\", not \"Default\", the desktop of the window"})
        )
    );
    assert_eq!(
        refused_pointer(
            denied,
            &own,
            &Err("OpenInputDesktop: Access is denied. (0x80070005)".to_string())
        ),
        Ok(
            json!({"unknown": "the input desktop is one that this user cannot open (OpenInputDesktop: Access is denied. (0x80070005)), not \"Default\", the desktop of the window"})
        )
    );
    assert_eq!(
        refused_pointer(denied, &own, &Ok("Default".to_string())),
        Err("pointer: Access is denied. (0x80070005)".to_string())
    );
    assert_eq!(
        refused_pointer(denied, &Err("GetThreadDesktop: The handle is invalid.".to_string()), &Ok("Screen-saver".to_string())),
        Err("pointer: Access is denied. (0x80070005); the desktop of the window: GetThreadDesktop: The handle is invalid.".to_string())
    );
}

/// Runs the messages of the test thread until ended holds or the test waited five seconds, and tells whether ended holds.
fn run_messages_until(ended: impl Fn() -> bool) -> bool {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
        TranslateMessage,
    };
    let wait = std::time::Duration::from_secs(5);
    let start = std::time::Instant::now();
    while !ended() && start.elapsed() < wait {
        // The wait returns at the next message of the thread or after the rest of the time, so the loop takes no turn without one.
        let rest = wait.saturating_sub(start.elapsed()).as_millis() as u32;
        unsafe { MsgWaitForMultipleObjects(None, false, rest, QS_ALLINPUT) };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _translated = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
    ended()
}

// contract: platform.windows.observation.occlusion-follows-show-cloak-and-destruction
#[test]
fn the_occlusion_observation_follows_the_show_and_the_cloak_of_the_window() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let states = Rc::new(RefCell::new(Vec::new()));
    let noting = states.clone();
    observe_occlusion(
        window.handle(),
        Box::new(move |shown| noting.borrow_mut().push(shown)),
    )
    .expect("no occlusion observation");
    show_transparent(&window);
    assert!(
        run_messages_until(|| *states.borrow() == [true]),
        "states {:?}",
        states.borrow()
    );
    set_cloaked(window.handle(), true).expect("the test window was not cloaked");
    assert!(
        run_messages_until(|| *states.borrow() == [true, false]),
        "states {:?}",
        states.borrow()
    );
    let key = window.handle();
    drop(window);
    assert!(
        run_messages_until(|| OCCLUSIONS.with(|occlusions| !occlusions.borrow().contains_key(&key))),
        "the observation outlived its window"
    );
}

// contract: platform.windows.observation.occlusion-follows-show-cloak-and-destruction
#[test]
fn a_gone_window_has_no_occlusion_observation() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let gone = window.handle();
    drop(window);
    assert_eq!(
        observe_occlusion(gone, Box::new(|_| {})),
        Err(format!("window occlusion: the window {gone:#x} is gone"))
    );
}

// The hooks run out of context, so the hide of a window can arrive after the window is gone; that event ends the observation without
// a change and without a failure.
// contract: platform.windows.observation.occlusion-follows-show-cloak-and-destruction
#[test]
fn an_event_of_a_gone_window_ends_its_occlusion_observation() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let states = Rc::new(RefCell::new(Vec::new()));
    let noting = states.clone();
    observe_occlusion(
        window.handle(),
        Box::new(move |shown| noting.borrow_mut().push(shown)),
    )
    .expect("no occlusion observation");
    let gone = window.0;
    drop(window);
    occlusion_changed(EVENT_OBJECT_HIDE, gone);
    assert!(
        OCCLUSIONS.with(|occlusions| !occlusions.borrow().contains_key(&(gone.0 as Handle))),
        "the observation outlived its window"
    );
    assert_eq!(*states.borrow(), Vec::<bool>::new());
}

// contract: platform.windows.window.screens-are-the-monitors
#[test]
fn the_screens_are_the_monitors_with_their_work_areas_and_scales() {
    use super::super::super::Platform;
    use super::super::Windows;
    use ::windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    show_transparent(&window);
    let screens = Windows.screens().expect("the displays were not read");
    let screens = screens.as_array().expect("the displays are no list");
    let count = unsafe { GetSystemMetrics(SM_CMONITORS) };
    assert_eq!(screens.len(), count as usize, "the displays {screens:?}");
    let number = |value: &Value| value.as_f64().expect("a member of a display is no number");
    for screen in screens {
        let visible = &screen["visible"];
        assert!(
            number(&screen["width"]) > 0.0
                && number(&screen["height"]) > 0.0
                && number(&screen["scale"]) >= 1.0
                && number(&visible["x"]) >= number(&screen["x"])
                && number(&visible["y"]) >= number(&screen["y"])
                && number(&visible["x"]) + number(&visible["width"])
                    <= number(&screen["x"]) + number(&screen["width"])
                && number(&visible["y"]) + number(&visible["height"])
                    <= number(&screen["y"]) + number(&screen["height"]),
            "the display {screen} is no monitor with its work area inside it and a scale of at least 1"
        );
    }
    let facts = read_facts(&window);
    let display = facts["display"]
        .as_u64()
        .expect("the window is on no display") as usize;
    let screen = &screens[display];
    let frame = window_rect(window.0).expect("no frame");
    let (x, y) = (
        f64::from(frame.left + frame.right) / 2.0,
        f64::from(frame.top + frame.bottom) / 2.0,
    );
    assert!(
        x >= number(&screen["x"])
            && x < number(&screen["x"]) + number(&screen["width"])
            && y >= number(&screen["y"])
            && y < number(&screen["y"]) + number(&screen["height"]),
        "the display {screen} of the window does not hold the frame {frame:?}"
    );
    let dpi = unsafe { GetDpiForWindow(window.0) };
    assert_eq!(number(&screen["scale"]), f64::from(dpi) / 96.0);
}

// contract: platform.windows.window.refresh-rate-is-the-rate-of-the-facts
#[test]
fn the_refresh_rate_of_a_window_is_the_rate_of_its_facts() {
    use super::super::super::Platform;
    use super::super::Windows;
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    show_transparent(&window);
    let rate = Windows
        .window_refresh_rate(window.handle())
        .expect("the refresh rate was not read");
    assert_eq!(json!(rate), read_facts(&window)["refreshRate"]);
    let gone = window.handle();
    drop(window);
    assert_eq!(Windows.window_refresh_rate(gone), Ok(None));
}

// contract: platform.windows.window.color-space-is-the-icc-profile-of-the-monitor
#[cfg(feature = "diagnostics")]
#[test]
fn the_color_space_of_a_window_is_the_icc_profile_of_its_monitor() {
    use super::super::super::Platform;
    use super::super::Windows;
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    show_transparent(&window);
    let space = Windows
        .window_color_space(window.handle())
        .expect("the color space was not read");
    let name = space["name"].as_str().expect("the color space has no name");
    let digest = space["iccSHA256"]
        .as_str()
        .expect("the color space has no profile digest");
    assert!(
        !name.is_empty()
            && digest.len() == 64
            && digest
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "the color space {space}, want the description and the lowercase SHA-256 of a profile"
    );
    let gone = window.handle();
    drop(window);
    assert!(
        Windows.window_color_space(gone).is_err(),
        "a destroyed window has a color space"
    );
}

/// The bytes of an ICC profile of version 4 whose desc tag of the type mluc holds a record of each language, country and text, in
/// their order.
#[cfg(feature = "diagnostics")]
fn mluc_profile(records: &[(&str, &str, &str)]) -> Vec<u8> {
    let texts: Vec<Vec<u16>> = records
        .iter()
        .map(|(_, _, text)| text.encode_utf16().collect())
        .collect();
    let mut tag = b"mluc\0\0\0\0".to_vec();
    tag.extend((records.len() as u32).to_be_bytes());
    tag.extend(12u32.to_be_bytes());
    let mut offset = 16 + 12 * records.len();
    for ((language, country, _), text) in records.iter().zip(&texts) {
        tag.extend(language.as_bytes());
        tag.extend(country.as_bytes());
        tag.extend((2 * text.len() as u32).to_be_bytes());
        tag.extend((offset as u32).to_be_bytes());
        offset += 2 * text.len();
    }
    for unit in texts.iter().flatten() {
        tag.extend(unit.to_be_bytes());
    }
    let mut profile = vec![0; 128];
    profile.extend(1u32.to_be_bytes());
    profile.extend(b"desc");
    profile.extend(144u32.to_be_bytes());
    profile.extend((tag.len() as u32).to_be_bytes());
    profile.extend(tag);
    profile
}

// contract: platform.windows.window.color-space-is-the-icc-profile-of-the-monitor
#[cfg(feature = "diagnostics")]
#[test]
fn the_name_of_a_color_space_is_the_description_of_its_profile() {
    // Windows installs the sRGB profile of version 2 with every system, the profile of a monitor that no profile was given.
    let root = std::env::var("SystemRoot").expect("the system has no SystemRoot");
    let srgb = std::fs::read(format!(
        r"{root}\System32\spool\drivers\color\sRGB Color Space Profile.icm"
    ))
    .expect("the sRGB profile was not read");
    assert_eq!(
        profile_description(&srgb),
        Ok("sRGB IEC61966-2.1".to_string())
    );
    assert_eq!(
        profile_description(&mluc_profile(&[
            ("de", "DE", "Farbraum"),
            ("en", "US", "Color space")
        ])),
        Ok("Color space".to_string())
    );
    assert_eq!(
        profile_description(&mluc_profile(&[
            ("de", "DE", "Farbraum"),
            ("fr", "FR", "Espace")
        ])),
        Ok("Farbraum".to_string())
    );
    assert!(
        profile_description(&srgb[..128]).is_err(),
        "a profile without a tag table has a description"
    );
}
