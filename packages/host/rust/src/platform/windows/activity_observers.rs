//! The activity of the application and of its windows on Windows (docs/spec/logging.md#entrances). Windows has no native library,
//! so the platform code records the events of the activity observers of the other systems in the host event log, with their names,
//! classes and fields. The observers run on the UI thread, whose message loop delivers the events of the system to them.

use std::cell::{Cell, RefCell};

use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use ::windows::Win32::System::Threading::GetCurrentProcessId;
use ::windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, WINEVENTPROC};
use ::windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use ::windows::Win32::UI::TextServices::{
    CLSID_TF_ThreadMgr, ITfInputProcessorProfileActivationSink,
    ITfInputProcessorProfileActivationSink_Impl, ITfSource, ITfThreadMgr, TF_IPSINK_FLAG_ACTIVE,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, DefWindowProcW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, GUITHREADINFO, GetClassNameW, GetForegroundWindow,
    GetGUIThreadInfo, GetWindowThreadProcessId, OBJID_WINDOW, SPI_SETWORKAREA,
    WINEVENT_OUTOFCONTEXT, WM_DISPLAYCHANGE, WM_SETTINGCHANGE, WS_EX_TOOLWINDOW,
};
use ::windows::core::{GUID, Interface, w};
use serde_json::json;

use super::observe::{record_observe_failure, record_registration};
use super::ui_thread::{class_window, on_ui_thread, post};
use crate::event_log::Level;
use crate::event_record::emit_native;

/// The state of the activity observers, which only the UI thread reads and changes.
#[derive(Default)]
struct Activity {
    installed: bool,
    /// This process; `active` tells whether the foreground window belongs to it, and `key` is that window.
    process: u32,
    active: bool,
    key: Option<HWND>,
    /// The process of the foreground window before the latest change, or 0 for none.
    previous: u32,
    /// The window that receives the broadcasts of the system about the displays.
    screen_window: Option<HWND>,
    /// The TSF objects that hold the advised sink, kept for the life of the process.
    input_source: Option<(ITfThreadMgr, ITfSource)>,
}

thread_local! {
    static ACTIVITY: RefCell<Activity> = RefCell::default();
}

/// Installs the activity observers on the UI thread and returns after they are installed; a second call installs nothing more. A
/// call on the UI thread installs them at once, and a call on another thread waits for the task of the UI thread, so the records of
/// the registration follow the policy that the caller applied before it. A registration that the system refuses stores
/// `native.observe.failed`, and the others still record their activity.
pub(super) fn observe_activity() -> Result<(), String> {
    if on_ui_thread() {
        install();
        return Ok(());
    }
    let (installed, wait) = std::sync::mpsc::channel();
    post(Box::new(move || {
        install();
        // The caller waits for this message; a send fails only when the caller no longer waits, which the log of the application
        // records.
        if let Err(error) = installed.send(()) {
            super::application_log::log_error(
                "the end of the installation of the activity observers",
                error,
            );
        }
    }))?;
    // The message loop of the UI thread runs the task; the host runs that loop for its whole life.
    wait.recv()
        .map_err(|_| "the UI thread dropped the installation of the activity observers".to_string())
}

/// Registers the observers on the UI thread.
fn install() {
    let installed = ACTIVITY.with_borrow_mut(|activity| {
        let installed = activity.installed;
        activity.installed = true;
        activity.process = unsafe { GetCurrentProcessId() };
        let foreground = unsafe { GetForegroundWindow() };
        activity.previous = window_process(foreground);
        activity.active = !foreground.is_invalid() && activity.previous == activity.process;
        activity.key = activity.active.then_some(foreground);
        installed
    });
    if installed {
        return;
    }
    // An out-of-context hook is delivered to this thread by its message loop. The foreground of every process tells the activation of
    // the application, and the minimize of the windows of this process their own state.
    let process = ACTIVITY.with_borrow(|activity| activity.process);
    win_event_hook(
        "activity.window_focus",
        "EVENT_SYSTEM_FOREGROUND",
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        0,
        Some(foreground_hook),
    );
    win_event_hook(
        "activity.window_state",
        "EVENT_SYSTEM_MINIMIZESTART..EVENT_SYSTEM_MINIMIZEEND",
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        process,
        Some(minimize_hook),
    );
    observe_screen();
    observe_input_source();
}

/// Installs an out-of-context WinEvent hook of the events from the first to the last of process (0 for every process).
fn win_event_hook(
    source: &str,
    target: &str,
    (first, last): (u32, u32),
    process: u32,
    callback: WINEVENTPROC,
) {
    let hook = unsafe {
        SetWinEventHook(
            first,
            last,
            None,
            callback,
            process,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if hook.is_invalid() {
        let failure = ::windows::core::Error::from_thread();
        record_observe_failure(
            source,
            "win_event_hook",
            &format!("SetWinEventHook: {failure}"),
        );
        return;
    }
    record_registration(source, "win_event_hook", target, "stored");
}

/// The process of window, or 0 for no window and for a window that is gone.
pub(super) fn window_process(window: HWND) -> u32 {
    let mut process = 0;
    // A window that is gone has no thread and leaves the process 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

unsafe extern "system" fn foreground_hook(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    foreground_changed(window);
}

/// Records the change of the foreground window: the key window of this process resigns, the application activates or resigns
/// active, and a window of this process becomes the key window, in that order. A move between two windows of the application
/// changes only the key window.
fn foreground_changed(window: HWND) {
    let process = window_process(window);
    let (resigned, activated, deactivated, key) = ACTIVITY.with_borrow_mut(|activity| {
        let resigned = activity.key.filter(|key| *key != window);
        if resigned.is_some() {
            activity.key = None;
        }
        let ours = !window.is_invalid() && process == activity.process;
        let activated = (ours && !activity.active).then_some(activity.previous);
        let deactivated = !ours && activity.active;
        activity.active = ours;
        let key = ours && activity.key != Some(window);
        if key {
            activity.key = Some(window);
        }
        activity.previous = process;
        (resigned, activated, deactivated, key)
    });
    if let Some(resigned) = resigned {
        record_window("native.window.resign_key", resigned);
    }
    if let Some(previous) = activated {
        // Windows has no bundle identifier, so the previous application is named by its process alone.
        emit_native(
            Level::Info,
            "native.app.activated",
            json!({"previous_pid": previous, "previous_bundle": ""}),
        );
    }
    if deactivated {
        let frontmost = (!window.is_invalid()).then_some(process);
        emit_native(
            Level::Info,
            "native.app.deactivated",
            json!({"frontmost_pid": frontmost, "frontmost_bundle": null}),
        );
    }
    if key {
        record_window("native.window.key", window);
    }
}

unsafe extern "system" fn minimize_hook(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    // The hook also reports the minimize of an object inside a window, which is no window of the application.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    if event == EVENT_SYSTEM_MINIMIZESTART {
        record_window("native.window.miniaturized", window);
    } else {
        record_window("native.window.deminiaturized", window);
    }
}

/// Stores the event of window with its handle and the class of the focus window of its thread, the first responder of the other
/// systems.
fn record_window(event: &str, window: HWND) {
    // events: native.window.key, native.window.resign_key, native.window.miniaturized, native.window.deminiaturized
    emit_native(
        Level::Info,
        event,
        json!({"window": window.0 as usize, "first_responder": focus_class(window)}),
    );
}

/// The class name of the focus window of the thread of window, or the empty text when the thread has no focus window or window is
/// gone. A focus that cannot be read is recorded as a failure of the activity.
fn focus_class(window: HWND) -> String {
    let thread = unsafe { GetWindowThreadProcessId(window, None) };
    if thread == 0 {
        // A window that is gone, as the key window that was closed, has no thread and no focus.
        return String::new();
    }
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    if let Err(failure) = unsafe { GetGUIThreadInfo(thread, &mut info) } {
        super::application_log::log_error(
            "activity",
            format!(
                "the focus of the window {:#x} cannot be read: {failure}",
                window.0 as usize
            ),
        );
        return String::new();
    }
    if info.hwndFocus.is_invalid() {
        return String::new();
    }
    class_of_focus(info.hwndFocus)
}

/// The class name of the focus window focus, or the empty text when it cannot be read, which is recorded as a failure of the
/// activity.
fn class_of_focus(focus: HWND) -> String {
    let mut name = [0u16; 256];
    let copied = unsafe { GetClassNameW(focus, &mut name) };
    if copied == 0 {
        super::application_log::log_error(
            "activity",
            format!(
                "the class of the focus {:#x} cannot be read: {}",
                focus.0 as usize,
                ::windows::core::Error::from_thread()
            ),
        );
        return String::new();
    }
    String::from_utf16_lossy(&name[..copied as usize])
}

unsafe extern "system" fn screen_window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // A change of the displays, and a change of the work area that the taskbar makes, change the screen parameters.
    if message == WM_DISPLAYCHANGE
        || message == WM_SETTINGCHANGE && wparam.0 == SPI_SETWORKAREA.0 as usize
    {
        emit_native(Level::Info, "native.screen.changed", json!({}));
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Creates the window that receives the broadcasts about the displays. The system broadcasts `WM_DISPLAYCHANGE` and
/// `WM_SETTINGCHANGE` to the top-level windows only, so it is a top-level window and not a message-only one; it is a tool window
/// that is never shown, so it has no taskbar button, and no window list of the application holds it.
fn observe_screen() {
    const SOURCE: &str = "activity.screen";
    const KIND: &str = "window_message";
    match class_window(
        w!("soksak-activity-screen"),
        Some(screen_window_proc),
        "the window of the broadcasts",
        None,
        WS_EX_TOOLWINDOW,
    ) {
        Ok(window) => {
            ACTIVITY.with_borrow_mut(|activity| activity.screen_window = Some(window));
            record_registration(SOURCE, KIND, "WM_DISPLAYCHANGE", "stored");
            record_registration(SOURCE, KIND, "WM_SETTINGCHANGE SPI_SETWORKAREA", "stored");
        }
        Err(failure) => record_observe_failure(SOURCE, KIND, &failure),
    }
}

/// The window that receives the broadcasts about the displays, once the observers are installed. Call it on the UI thread.
#[cfg(test)]
fn screen_window() -> Option<HWND> {
    ACTIVITY.with_borrow(|activity| activity.screen_window)
}

/// TF_PROFILETYPE_KEYBOARDLAYOUT, the profile type of a keyboard layout in TF_INPUTPROCESSORPROFILE.
pub(super) const PROFILE_TYPE_KEYBOARD_LAYOUT: u32 = 2;

/// Receives the identifier of each input profile that TSF activates on the UI thread (input_source.rs).
pub(super) type ProfileActivated = fn(&str);

thread_local! {
    /// The receiver of the activated profiles, set by the first selection of an input source.
    pub(super) static PROFILE_ACTIVATED: Cell<Option<ProfileActivated>> = const { Cell::new(None) };
}

/// The platform identifier of an input profile: `layout:<language>:<keyboard layout>` for a keyboard layout and
/// `tip:<language>:<class>:<profile>` for an input processor, in hexadecimal digits.
pub(super) fn profile_identifier(
    kind: u32,
    language: u16,
    class: &GUID,
    profile: &GUID,
    layout: usize,
) -> String {
    if kind == PROFILE_TYPE_KEYBOARD_LAYOUT {
        return format!("layout:{language:04X}:{:08X}", layout as u32);
    }
    format!(
        "tip:{language:04X}:{}:{}",
        guid_text(class),
        guid_text(profile)
    )
}

/// The GUID in hexadecimal digits without braces.
pub(super) fn guid_text(id: &GUID) -> String {
    let d = id.data4;
    format!(
        "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        id.data1, id.data2, id.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

/// The sink that TSF calls on the UI thread at each activation of an input profile, a keyboard layout or an input method.
#[::windows_core::implement(ITfInputProcessorProfileActivationSink)]
struct ProfileSink;

impl ITfInputProcessorProfileActivationSink_Impl for ProfileSink_Impl {
    fn OnActivated(
        &self,
        kind: u32,
        language: u16,
        class: *const GUID,
        _: *const GUID,
        profile: *const GUID,
        layout: HKL,
        flags: u32,
    ) -> ::windows::core::Result<()> {
        // TSF reports the profile that was deactivated and the one that was activated; the activation is the change.
        if flags & TF_IPSINK_FLAG_ACTIVE != 0 {
            emit_native(Level::Info, "native.input.source_changed", json!({}));
            // SAFETY: TSF passes the class and the profile of the activated profile for the duration of the call.
            // default: TSF passes no class and no profile for some profiles, which read as the null GUID
            let read = |id: *const GUID| unsafe { id.as_ref() }.copied().unwrap_or_default();
            let (class, profile) = (read(class), read(profile));
            let identifier =
                profile_identifier(kind, language, &class, &profile, layout.0 as usize);
            if let Some(activated) = PROFILE_ACTIVATED.get() {
                activated(&identifier);
            }
        }
        Ok(())
    }
}

/// Advises the profile activation sink on the source of the TSF thread manager of the UI thread, which reports each change of the
/// keyboard layout or of the input method of the thread.
fn observe_input_source() {
    const SOURCE: &str = "activity.input_source";
    const KIND: &str = "tsf_sink";
    let advised = (|| -> Result<(ITfThreadMgr, ITfSource), String> {
        // The thread manager is an object of the single-threaded apartment of the UI thread, which the start can reach before the
        // framework entered it; a thread in that apartment answers S_FALSE. The UI thread stays in the apartment for the life of
        // the process, so no CoUninitialize follows (docs/spec/logging.md#entrances).
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(|e| format!("the COM apartment of the UI thread: {e}"))?;
        let manager: ITfThreadMgr =
            unsafe { CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER) }
                .map_err(|e| format!("CoCreateInstance of the TSF thread manager: {e}"))?;
        let source: ITfSource = manager
            .cast()
            .map_err(|e| format!("ITfSource of the TSF thread manager: {e}"))?;
        let sink: ITfInputProcessorProfileActivationSink = ProfileSink.into();
        unsafe { source.AdviseSink(&ITfInputProcessorProfileActivationSink::IID, &sink) }
            .map_err(|e| format!("AdviseSink of ITfInputProcessorProfileActivationSink: {e}"))?;
        Ok((manager, source))
    })();
    match advised {
        Ok(objects) => {
            ACTIVITY.with_borrow_mut(|activity| activity.input_source = Some(objects));
            record_registration(
                SOURCE,
                KIND,
                "ITfInputProcessorProfileActivationSink",
                "stored",
            );
        }
        Err(failure) => record_observe_failure(SOURCE, KIND, &failure),
    }
}

#[cfg(test)]
#[path = "activity_observers_test.rs"]
pub(super) mod tests;
