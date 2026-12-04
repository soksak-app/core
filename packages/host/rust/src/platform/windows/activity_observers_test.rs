use super::*;

use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use ::windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD, ITfInputProcessorProfileMgr,
    TF_INPUTPROCESSORPROFILE, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, EnumWindows,
    GWL_EXSTYLE, GetMessageW, GetShellWindow, GetWindowLongPtrW, IsWindowVisible, MSG,
    RegisterClassExW, SW_MINIMIZE, SW_RESTORE, SendMessageW, SetForegroundWindow, ShowWindowAsync,
    WINDOW_EX_STYLE, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use ::windows::core::{BOOL, PCWSTR};
use serde_json::Value;

use crate::event_record::buffered_events;

/// The longest wait for a record or for a task of the UI thread.
const WAIT: Duration = Duration::from_secs(5);

/// The tests of the activity share the foreground and the UI thread of the process, so they run one at a time.
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    // A test that failed holds no state of the lock, so the next test runs.
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Runs the UI thread of the tasks on a thread of its own with a message loop, as the framework runs it.
fn start_test_ui_thread() {
    static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
    let started = STARTED.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        crate::routine::spawn_named("test-ui-thread", move || {
            let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .map_err(|e| format!("COM: {e}"))
                .and_then(|()| super::super::ui_thread::start_task_window());
            let failed = started.is_err();
            sender
                .send(started)
                .expect("the test waits for the UI thread");
            if failed {
                return;
            }
            let mut message = MSG::default();
            while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
        });
        receiver.recv().expect("the UI thread answers")
    });
    started.as_ref().expect("the UI thread starts");
}

/// Runs task on the UI thread and returns its result.
fn on_ui<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::channel();
    post(Box::new(move || {
        sender.send(task()).expect("the test waits for the task");
    }))
    .expect("the UI thread takes the task");
    receiver.recv_timeout(WAIT).expect("the UI task ran")
}

/// Starts the UI thread of the test and installs the activity observers on it.
fn observe_on_test_thread() {
    start_test_ui_thread();
    observe_activity().expect("the observers are installed");
    // The installation is a task of the UI thread, so a later task runs after it.
    on_ui(|| ());
}

/// The number of records of the start buffer so far.
fn record_count() -> usize {
    buffered_events().len()
}

/// Waits until a record after the first `from` records matches, and returns its index. The start buffer announces no record, so
/// the test reads it again after a short sleep.
fn wait_record(from: usize, what: &str, matches: impl Fn(&str, &Value) -> bool) -> usize {
    let deadline = Instant::now() + WAIT;
    loop {
        let records = buffered_events();
        if let Some(index) = records
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, (name, fields))| matches(name, fields))
            .map(|(index, _)| index)
        {
            return index;
        }
        assert!(
            Instant::now() < deadline,
            "no record {what} after record {from}; records: {:?}",
            &records[from.min(records.len())..]
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Matches the record of event for window.
fn window_record(event: &'static str, window: usize) -> impl Fn(&str, &Value) -> bool {
    move |name, fields| name == event && fields["window"] == window
}

unsafe extern "system" fn test_window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Creates a shown top-level window of the UI thread and returns its handle. Call it on the UI thread.
fn test_window() -> usize {
    static CLASS: OnceLock<()> = OnceLock::new();
    let instance =
        unsafe { ::windows::Win32::System::LibraryLoader::GetModuleHandleW(PCWSTR::null()) }
            .expect("the module of the process");
    CLASS.get_or_init(|| {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(test_window_proc),
            hInstance: instance.into(),
            lpszClassName: w!("soksak-activity-test"),
            ..Default::default()
        };
        assert_ne!(
            unsafe { RegisterClassExW(&class) },
            0,
            "the test window class"
        );
    });
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("soksak-activity-test"),
            w!("soksak-activity-test"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            300,
            200,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
    .expect("the test window");
    window.0 as usize
}

/// Destroys the test window. Call it on the UI thread.
fn destroy(window: usize) {
    unsafe { DestroyWindow(HWND(window as *mut _)) }.expect("the test window is destroyed");
}

/// Makes window the foreground window. The system lets the process that holds the foreground input set the foreground, so the UI
/// thread shares the input state of the foreground thread for the call. Call it on the UI thread.
fn bring_to_front(window: usize) {
    let window = HWND(window as *mut _);
    let thread = unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) };
    let own = unsafe { GetCurrentThreadId() };
    let attached = thread != 0 && thread != own;
    if attached {
        unsafe { AttachThreadInput(own, thread, true) }
            .ok()
            .expect("the input of the foreground thread is attached");
    }
    unsafe { BringWindowToTop(window) }.expect("the window is brought to the top");
    let set = unsafe { SetForegroundWindow(window) }.as_bool();
    if attached {
        unsafe { AttachThreadInput(own, thread, false) }
            .ok()
            .expect("the input of the foreground thread is detached");
    }
    assert!(
        set,
        "the window {window:?} did not become the foreground window"
    );
}

// contract: platform.windows.activity.registrations-are-recorded
#[test]
fn every_observer_of_the_activity_records_its_registration() {
    let _serial = serial();
    observe_on_test_thread();
    for (source, kind, target) in [
        (
            "activity.window_focus",
            "win_event_hook",
            "EVENT_SYSTEM_FOREGROUND",
        ),
        (
            "activity.window_state",
            "win_event_hook",
            "EVENT_SYSTEM_MINIMIZESTART..EVENT_SYSTEM_MINIMIZEEND",
        ),
        ("activity.screen", "window_message", "WM_DISPLAYCHANGE"),
        (
            "activity.screen",
            "window_message",
            "WM_SETTINGCHANGE SPI_SETWORKAREA",
        ),
        (
            "activity.input_source",
            "tsf_sink",
            "ITfInputProcessorProfileActivationSink",
        ),
    ] {
        wait_record(
            0,
            &format!("registered {source} {target}"),
            |name, fields| {
                name == "native.observe.registered"
                    && fields["source"] == source
                    && fields["kind"] == kind
                    && fields["target"] == target
                    && fields["mode"] == "stored"
            },
        );
    }
    let before = record_count();
    observe_activity().expect("a second installation is accepted");
    on_ui(|| ());
    let records = buffered_events();
    for (name, fields) in &records[before..] {
        assert!(
            name != "native.observe.registered" && name != "native.observe.failed",
            "a second installation recorded {name} {fields}"
        );
    }
    for (name, fields) in &records {
        assert_ne!(
            name, "native.observe.failed",
            "a registration failed: {fields}"
        );
    }
}

// contract: platform.windows.activity.foreground-records-the-application-and-its-windows
#[test]
fn the_foreground_records_the_application_and_its_windows() {
    let _serial = serial();
    observe_on_test_thread();
    let (first, second, shell) = on_ui(|| {
        (
            test_window(),
            test_window(),
            unsafe { GetShellWindow() }.0 as usize,
        )
    });
    assert_ne!(shell, 0, "no shell window to give the foreground to");
    let shell_process = window_process(HWND(shell as *mut _));

    // Another process takes the foreground, so the application resigns active with that process in front.
    let from = record_count();
    on_ui(move || bring_to_front(first));
    wait_record(
        from,
        "key of the first window",
        window_record("native.window.key", first),
    );
    let from = record_count();
    on_ui(move || bring_to_front(shell));
    wait_record(
        from,
        "resign key of the first window",
        window_record("native.window.resign_key", first),
    );
    wait_record(from, "deactivation", |name, fields| {
        name == "native.app.deactivated"
            && fields["frontmost_pid"] == shell_process
            && fields["frontmost_bundle"].is_null()
    });

    // A window of the application takes the foreground back: the application activates with the process that was in front.
    let from = record_count();
    on_ui(move || bring_to_front(second));
    let activated = wait_record(from, "activation", |name, fields| {
        name == "native.app.activated"
            && fields["previous_pid"] == shell_process
            && fields["previous_bundle"] == ""
    });
    let key = wait_record(
        from,
        "key of the second window",
        window_record("native.window.key", second),
    );
    assert!(
        key > activated,
        "the key of the window ({key}) came before the activation of the application ({activated})"
    );
    assert_eq!(
        buffered_events()[key].1["first_responder"],
        "soksak-activity-test",
        "the focus of the key window is its class"
    );

    // A move between two windows of the application changes the key window and not the active state.
    let from = record_count();
    on_ui(move || bring_to_front(first));
    wait_record(
        from,
        "resign key of the second window",
        window_record("native.window.resign_key", second),
    );
    wait_record(
        from,
        "key of the first window again",
        window_record("native.window.key", first),
    );
    on_ui(|| ());
    for (name, fields) in &buffered_events()[from..] {
        assert!(
            name != "native.app.activated" && name != "native.app.deactivated",
            "a move between windows of the application recorded {name} {fields}"
        );
    }
    on_ui(move || {
        destroy(first);
        destroy(second);
    });
}

// contract: platform.windows.activity.minimize-and-restore-are-recorded
#[test]
fn the_minimize_and_the_restore_of_a_window_are_recorded() {
    let _serial = serial();
    observe_on_test_thread();
    let window = on_ui(test_window);
    let from = record_count();
    on_ui(move || unsafe { ShowWindowAsync(HWND(window as *mut _), SW_MINIMIZE) }.as_bool());
    wait_record(
        from,
        "miniaturized",
        window_record("native.window.miniaturized", window),
    );
    let from = record_count();
    on_ui(move || unsafe { ShowWindowAsync(HWND(window as *mut _), SW_RESTORE) }.as_bool());
    wait_record(
        from,
        "deminiaturized",
        window_record("native.window.deminiaturized", window),
    );
    on_ui(move || destroy(window));
}

unsafe extern "system" fn find_window(each: HWND, wanted: LPARAM) -> BOOL {
    let wanted = wanted.0 as *mut (usize, bool);
    // SAFETY: the test passes the address of its pair, which outlives the enumeration.
    let wanted = unsafe { &mut *wanted };
    if each.0 as usize == wanted.0 {
        wanted.1 = true;
    }
    BOOL::from(true)
}

// contract: platform.windows.activity.screen-window-receives-broadcasts-and-is-listed-nowhere
#[test]
fn the_screen_window_receives_the_broadcasts_and_is_listed_nowhere() {
    let _serial = serial();
    observe_on_test_thread();
    let window = on_ui(|| screen_window().map(|window| window.0 as usize))
        .expect("a window receives the broadcasts of the system");
    let handle = HWND(window as *mut _);
    assert!(
        !unsafe { IsWindowVisible(handle) }.as_bool(),
        "the window of the broadcasts is visible"
    );
    let style = unsafe { GetWindowLongPtrW(handle, GWL_EXSTYLE) } as u32;
    assert_ne!(
        style & WS_EX_TOOLWINDOW.0,
        0,
        "the window of the broadcasts has the extended style {style:#x} without WS_EX_TOOLWINDOW"
    );
    // A broadcast is delivered to each top-level window, which EnumWindows lists; a message-only window is not one.
    let mut wanted = (window, false);
    unsafe { EnumWindows(Some(find_window), LPARAM(&mut wanted as *mut _ as isize)) }
        .expect("the top-level windows are listed");
    assert!(
        wanted.1,
        "the window of the broadcasts is not a top-level window"
    );
    for (what, message, parameter, recorded) in [
        ("WM_DISPLAYCHANGE", WM_DISPLAYCHANGE, 32, 1),
        (
            "WM_SETTINGCHANGE SPI_SETWORKAREA",
            WM_SETTINGCHANGE,
            SPI_SETWORKAREA.0 as usize,
            1,
        ),
        (
            "WM_SETTINGCHANGE of another setting",
            WM_SETTINGCHANGE,
            0x0059,
            0,
        ),
    ] {
        let from = record_count();
        on_ui(move || unsafe {
            SendMessageW(
                HWND(window as *mut _),
                message,
                Some(WPARAM(parameter)),
                Some(LPARAM(0)),
            )
            .0
        });
        let count = buffered_events()[from..]
            .iter()
            .filter(|(name, _)| name == "native.screen.changed")
            .count();
        assert_eq!(count, recorded, "{what} recorded native.screen.changed");
    }
}

// contract: platform.windows.activity.keyboard-layout-change-is-recorded
#[test]
fn the_change_of_the_keyboard_layout_is_recorded() {
    let _serial = serial();
    observe_on_test_thread();
    // TSF reports the profiles of a thread whose window has the focus.
    let window = on_ui(|| {
        let window = test_window();
        bring_to_front(window);
        window
    });
    wait_record(
        0,
        "key of the window",
        window_record("native.window.key", window),
    );
    on_ui(|| ());
    // The keyboard profile of the thread is deactivated and activated again through TSF, as the language switch of the taskbar
    // changes it, so the test changes no profile that the user enabled. After the deactivation the thread has no input language
    // of that profile, so the activation does not require one.
    let from = record_count();
    on_ui(|| {
        let manager: ITfInputProcessorProfileMgr = unsafe {
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)
        }
        .expect("the TSF profile manager");
        let mut active = TF_INPUTPROCESSORPROFILE::default();
        unsafe { manager.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut active) }
            .expect("the active keyboard profile");
        unsafe {
            manager.DeactivateProfile(
                active.dwProfileType,
                active.langid,
                &active.clsid,
                &active.guidProfile,
                active.hkl,
                0,
            )
        }
        .expect("the keyboard profile is deactivated");
        unsafe {
            manager.ActivateProfile(
                active.dwProfileType,
                active.langid,
                &active.clsid,
                &active.guidProfile,
                active.hkl,
                TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
            )
        }
        .expect("the keyboard profile is activated again");
    });
    wait_record(from, "input source change", |name, fields| {
        name == "native.input.source_changed" && fields == &serde_json::json!({})
    });
    on_ui(move || destroy(window));
}
