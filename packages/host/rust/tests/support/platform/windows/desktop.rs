//! The desktop of the Windows tests: the desktop lock that a test holds while it shows a window, moves the foreground or the focus,
//! sends input or captures a window, the input desktop that a test that sends input checks, and the input of a person that such a
//! test sends (docs/spec/verification.md#windows-desktop-lock). The host tests of src and the tests of the frameworks share them,
//! which read and change only the state of Win32 and of the session.

use std::io::Write;
use std::marker::PhantomData;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, HANDLE, POINT, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
    SetThreadExecutionState,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetUserObjectInformationW,
    OpenInputDesktop, UOI_NAME,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId, ReleaseMutex};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetSystemMetrics, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
    QS_ALLINPUT, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    TranslateMessage,
};
use windows::core::{PCWSTR, w};

/// The name of the desktop lock of the Windows tests of both hosts, a mutex of the session that the Go tests take under the same name.
const DESKTOP_LOCK: PCWSTR = w!(r"Local\soksak-windows-desktop-tests");

/// The time after which a test that waits for the desktop lock writes again which test of this process holds it. No event announces
/// that a wait is long, so the wait wakes at this interval only to write that line; it ends only when the lock is free.
const LOCK_REPORT: Duration = Duration::from_secs(60);

/// The execution state that the holder of the desktop lock requires (docs/spec/verification.md#windows-desktop-lock).
pub const AWAKE: EXECUTION_STATE =
    EXECUTION_STATE(ES_CONTINUOUS.0 | ES_DISPLAY_REQUIRED.0 | ES_SYSTEM_REQUIRED.0);

/// The name of the test of this process that holds the desktop lock, which a test that waits long names.
static HOLDER: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The hold of the desktop lock by a test. The windows, the foreground window, the keyboard focus, the cursor and the input of the
/// system belong to the one desktop of the session, so a test that shows a window, moves the foreground or the focus, sends input or
/// captures a window on the screen changes what another such test reads; each of them holds the lock, so they run one at a time in a
/// process and across the test processes of the Go and the Rust host. The lock is a mutex, which only the thread that took it
/// releases, so the hold is not Send: its drop runs on that thread, and a release that fails fails the test. The thread requires the
/// display and the system from the hold to the release (AWAKE), so neither the screen saver nor the lock of an idle session starts
/// during a run (docs/spec/verification.md#windows-desktop-lock).
pub struct DesktopHold {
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
                windows::core::Error::from_thread()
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
pub fn hold_desktop() -> DesktopHold {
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
            windows::core::Error::from_thread()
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
        windows::core::Error::from_thread()
    );
    hold
}

/// The failure of a test that needs the input of the system, or None while the desktop Default takes the input of the session. A
/// screen saver and a locked session take the input on desktops of their own, `Screen-saver` and `Winlogon`, which the user
/// cannot open, and Windows gives the input of SendInput only to the windows of the input desktop; the failure names the input
/// desktop, or the error that reading it gave.
pub fn input_desktop_failure() -> Option<String> {
    let lead = "the input of the system reaches the windows of this session only while the desktop Default takes the input, and the input desktop is";
    match input_desktop() {
        Ok(name) if name == "Default" => None,
        Ok(name) => Some(format!(
            "{lead} \"{name}\": unlock the session and end its screen saver"
        )),
        Err(failure) => Some(format!(
            "{lead} one that this user cannot open ({failure}): unlock the session and end its screen saver"
        )),
    }
}

/// The name of the desktop that takes the input of the session, or the error that reading it gave.
fn input_desktop() -> Result<String, String> {
    // SAFETY: the call opens the input desktop for reading, and the handle is closed below.
    let desktop = unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) }
        .map_err(|e| format!("OpenInputDesktop: {e}"))?;
    let mut name = [0u16; 256];
    let mut needed = 0u32;
    // SAFETY: the buffer and its size in bytes describe name, which the call fills.
    let read = unsafe {
        GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast()),
            std::mem::size_of_val(&name) as u32,
            Some(&mut needed),
        )
    }
    .map_err(|e| format!("GetUserObjectInformationW: {e}"));
    // SAFETY: the handle came from OpenInputDesktop and is closed once.
    let closed = unsafe { CloseDesktop(desktop) }.map_err(|e| format!("CloseDesktop: {e}"));
    read.and(closed)?;
    // needed is the size of the name in bytes with its terminating NUL.
    let length = (needed as usize / 2).saturating_sub(1);
    String::from_utf16(&name[..length]).map_err(|e| format!("the name of the input desktop: {e}"))
}

/// Sends the input of a person at point of the screen through SendInput: a move there, and a press and a release of the left button
/// when press holds, with extra as the extra information of each input. The system gives the foreground to the process whose
/// window takes the input of a person, so a test that activates its windows sends such a press first.
pub fn send_person(press: bool, point: POINT, extra: usize) {
    // SAFETY: the calls read metrics of the system.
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
    // SAFETY: inputs holds initialized mouse inputs of the given size.
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(
        sent as usize,
        inputs.len(),
        "SendInput inserted {sent} of the {} inputs of the person: {}",
        inputs.len(),
        windows::core::Error::from_thread()
    );
}
