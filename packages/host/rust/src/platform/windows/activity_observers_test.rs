use super::*;

use std::sync::OnceLock;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ::windows::Win32::Foundation::{POINT, RECT};
use ::windows::Win32::Graphics::Gdi::ClientToScreen;
use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput,
};
use ::windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, GUID_TFCAT_TIP_KEYBOARD, ITfInputProcessorProfileMgr,
    TF_INPUTPROCESSORPROFILE, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, DispatchMessageW, EnumWindows, GA_ROOT,
    GWL_EXSTYLE, GetAncestor, GetClientRect, GetCursorPos, GetMessageW, GetShellWindow,
    GetSystemMetrics, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, IsWindowVisible, MSG,
    RegisterClassExW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SW_MINIMIZE, SW_RESTORE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, ShowWindowAsync, WINDOW_EX_STYLE,
    WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WindowFromPoint,
};
use ::windows::core::{BOOL, PCWSTR};
use serde_json::Value;

use crate::event_record::buffered_events;
use crate::platform::windows::window::tests::{DesktopHold, hold_desktop};

/// The longest wait for a record or for a task of the UI thread.
const WAIT: Duration = Duration::from_secs(5);

/// The tests of the activity share the foreground and the UI thread of the process, so they run one at a time, under the desktop
/// lock that every test of the desktop holds.
fn serial() -> DesktopHold {
    hold_desktop()
}

/// Runs the UI thread of the tasks on a thread of its own with a message loop, as the framework runs it.
pub(in crate::platform) fn start_test_ui_thread() {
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
pub(in crate::platform) fn on_ui<T: Send + 'static>(
    task: impl FnOnce() -> T + Send + 'static,
) -> T {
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
    // The installation returns after the observers are installed, also from a thread other than the UI thread.
    observe_activity().expect("the observers are installed");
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

/// Creates a shown top-level window of the UI thread and returns its handle. Call it on the UI thread. The show leaves the foreground
/// where it was: a window that its creation activated would add the records of that activation, which the observers record after
/// the creation returned, among the records that a test waits for.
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
            WS_OVERLAPPEDWINDOW,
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
    // ShowWindow answers whether the window was visible before, which a new window was not.
    let _was_visible = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
    window.0 as usize
}

/// Destroys the test window. Call it on the UI thread.
fn destroy(window: usize) {
    unsafe { DestroyWindow(HWND(window as *mut _)) }.expect("the test window is destroyed");
}

/// Makes window the foreground window as a person does, and returns once the observers recorded it as the key window when it is a
/// window of this process. The system gives the foreground to the window that a person presses, and lets the process that is in
/// front give it to another window (SetForegroundWindow); it refuses SetForegroundWindow to any other process, such as a test
/// process that a shell in the background started. So while another process is in front, a window of this process is pressed
/// through the input of the system, as diagnostics.input.person presses; while this process is in front, it sets the foreground.
/// Call it on the test thread, so the UI thread handles the press.
fn bring_to_front(window: usize) {
    let native = HWND(window as *mut _);
    let own = unsafe { GetCurrentProcessId() };
    let front = unsafe { GetForegroundWindow() };
    if window_process(front) == own {
        assert!(
            unsafe { SetForegroundWindow(native) }.as_bool(),
            "the system refused the foreground to the window {window:#x} while the window {:#x} of this process is in front",
            front.0 as usize
        );
        return;
    }
    assert_eq!(
        window_process(native),
        own,
        "the window {window:#x} of another process takes the foreground only while this process is in front, and the window {:#x} of process {} is in front",
        front.0 as usize,
        window_process(front)
    );
    let from = record_count();
    raise(native, HWND_TOPMOST);
    let point = window_center(native);
    let under = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
    if under != native {
        raise(native, HWND_NOTOPMOST);
        panic!(
            "the window {:#x} covers the point {point:?} of the window {window:#x}, so a press does not reach it",
            under.0 as usize
        );
    }
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor) }.expect("the place of the cursor");
    send_person(true, point, 0);
    // The cursor goes back where it was, so the press leaves the desktop as it found it.
    send_person(false, cursor, 0);
    wait_record(
        from,
        "key of the pressed window",
        window_record("native.window.key", window),
    );
    raise(native, HWND_NOTOPMOST);
}

/// Places window first among the windows of its band: HWND_TOPMOST above every window that is not topmost, so a press reaches it,
/// and HWND_NOTOPMOST back among them.
pub(in crate::platform) fn raise(window: HWND, band: HWND) {
    unsafe {
        SetWindowPos(
            window,
            Some(band),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .expect("the window was not placed in its band");
}

/// The centre of the client area of window on the screen.
pub(in crate::platform) fn window_center(window: HWND) -> POINT {
    let mut client = RECT::default();
    unsafe { GetClientRect(window, &mut client) }.expect("the client area of the window");
    let mut point = POINT {
        x: client.right / 2,
        y: client.bottom / 2,
    };
    assert!(
        unsafe { ClientToScreen(window, &mut point) }.as_bool(),
        "the client area of the window {:#x} has no place on the screen",
        window.0 as usize
    );
    point
}

/// Sends the press or the move of a person at point through the input of the system: a move of the pointer to the point in absolute
/// coordinates of the virtual desktop and, for a press, the down and the up of the left button there, as diagnostics.input.person
/// sends them, with extra as the extra information of each input: PERSON_MARK, the mark of diagnostics.input.person, makes an
/// injected input the input of a person, and any other value an input that another program sends. The person input is a module of
/// the diagnostic builds, and the tests that send a person's input run in every build, so this builds the inputs.
pub(in crate::platform) fn send_person(press: bool, point: POINT, extra: usize) {
    let (left, top, width, height) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    assert!(width > 0 && height > 0, "the virtual desktop has no size");
    // The system maps the coordinate n to the pixel n * length / 65536, rounded down, so the pixel takes the quotient rounded up.
    let absolute = |offset: i32, length: i32| {
        ((i64::from(offset) * 65536 + i64::from(length) - 1) / i64::from(length)).clamp(0, 65535)
            as i32
    };
    let place = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    let mut flags = vec![place];
    if press {
        flags.push(place | MOUSEEVENTF_LEFTDOWN);
        flags.push(place | MOUSEEVENTF_LEFTUP);
    }
    let inputs: Vec<INPUT> = flags
        .into_iter()
        .map(|flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: absolute(point.x - left, width),
                    dy: absolute(point.y - top, height),
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: extra,
                },
            },
        })
        .collect();
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(
        sent as usize,
        inputs.len(),
        "SendInput inserted {sent} of the {} inputs of the person: {}",
        inputs.len(),
        ::windows::core::Error::from_thread()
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
        // The installation returned after the observers were installed, so the registrations are recorded without a wait.
        let records = buffered_events();
        assert!(
            records.iter().any(|(name, fields)| {
                name == "native.observe.registered"
                    && fields["source"] == source
                    && fields["kind"] == kind
                    && fields["target"] == target
                    && fields["mode"] == "stored"
            }),
            "no registration {source} {target} when the installation returned; records: {records:?}"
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
    bring_to_front(first);
    wait_record(
        from,
        "key of the first window",
        window_record("native.window.key", first),
    );
    let from = record_count();
    bring_to_front(shell);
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
    bring_to_front(second);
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
    bring_to_front(first);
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
    let window = on_ui(test_window);
    bring_to_front(window);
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

// A focus whose class cannot be read, as a window that is gone, gives the empty class and is recorded as a failure of the activity in
// the records of the native layer.
// contract: platform.windows.activity.unreadable-focus-is-recorded
#[test]
fn a_focus_whose_class_cannot_be_read_is_recorded() {
    let _serial = serial();
    start_test_ui_thread();
    let gone = on_ui(|| {
        let window = test_window();
        destroy(window);
        window
    });
    let from = record_count();
    assert_eq!(class_of_focus(HWND(gone as *mut _)), "");
    let prefix = format!("the class of the focus {gone:#x} cannot be read: ");
    let records: Vec<String> = buffered_events()[from..]
        .iter()
        .filter(|(_, fields)| {
            fields["where"] == "activity"
                && fields["text"]
                    .as_str()
                    .is_some_and(|text| text.starts_with(&prefix))
        })
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(records, ["native.record.error"]);
}
