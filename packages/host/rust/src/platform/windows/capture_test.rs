use super::*;

use std::collections::HashSet;
use std::io::Cursor;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use ::windows::Win32::Foundation::{COLORREF, POINT};
use ::windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use ::windows::Win32::Graphics::Dwm::DwmFlush;
use ::windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateSolidBrush, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW,
    RedrawWindow,
};
use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use ::windows::Win32::System::LibraryLoader::GetModuleHandleW;
use ::windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, IsIconic,
    IsWindow, MSG, RegisterClassExW, SW_MINIMIZE, SetWindowLongPtrW, ShowWindow, WINDOW_EX_STYLE,
    WINDOW_STYLE, WNDCLASSEXW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use ::windows::core::PCWSTR;

use super::super::capture_recording::end_wait;
use super::super::ui_thread::{post, start_task_window};

use crate::platform::windows::window::tests::hold_desktop;

/// The tokens of the stills of the tests, above the tokens of the recording tests, so no end of a test ends a wait of another.
static TEST_TOKENS: AtomicU64 = AtomicU64::new(1 << 41);

/// The longest wait for a task of the UI thread.
const WAIT: Duration = Duration::from_secs(5);

/// The time after which a test ends the wait of its capture call, so a capture that waits for a frame that never comes fails the
/// test with the end of its wait instead of holding the desktop lock for ever.
const TEST_TIME: Duration = Duration::from_secs(30);

/// The time after which a capture test fails whatever call blocks its body, so it releases the desktop lock. It is longer than
/// TEST_TIME, after which the test ends the waits of its capture calls, so it fails only a body that blocks outside those waits.
const TEST_DEADLINE: Duration = Duration::from_secs(90);

/// Runs body on a thread of its own and fails the test when body has not ended after TEST_DEADLINE. The failure writes a minidump of
/// the process, whose thread stacks name the call that blocks, and names the capture records of the test; the body runs on, and a
/// later capture test of the process finds its recording.
pub(crate) fn within_deadline(body: impl FnOnce() + Send + 'static) {
    let name = std::thread::current()
        .name()
        .map(str::to_string)
        // default: libtest names the thread of each test, and a test without a name is named by the module.
        .unwrap_or_else(|| "capture test".to_string());
    let from = crate::event_record::buffered_events().len();
    let (ended, outcome) = mpsc::channel();
    let thread_name = name.clone();
    std::thread::Builder::new()
        .name(format!("{name} body"))
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
            if let Err(mpsc::SendError(late)) = ended.send(result) {
                eprintln!(
                    "{thread_name}: the body ended after the deadline of the test, {}",
                    if late.is_ok() {
                        "without a failure"
                    } else {
                        "with a failure"
                    }
                );
            }
        })
        .expect("the thread of the test body starts");
    match outcome.recv_timeout(TEST_DEADLINE) {
        Ok(Ok(())) => {}
        Ok(Err(failure)) => std::panic::resume_unwind(failure),
        Err(_) => {
            let records: Vec<String> = crate::event_record::buffered_events()[from..]
                .iter()
                .filter(|(event, fields)| {
                    event.starts_with("native.capture")
                        || fields["where"]
                            .as_str()
                            .is_some_and(|place| place.starts_with("capture"))
                })
                .map(|(event, fields)| format!("{event} {fields}"))
                .collect();
            let dump = match write_dump(&name) {
                Ok(path) => format!("the stacks of the process are in {}", path.display()),
                Err(failure) => format!("the stacks of the process were not written: {failure}"),
            };
            panic!(
                "{name} did not end within {} s; {dump}; its capture records: {records:#?}",
                TEST_DEADLINE.as_secs()
            );
        }
    }
}

/// Writes a minidump of this process with the stacks of its threads into the temporary folder and returns its path.
fn write_dump(name: &str) -> Result<std::path::PathBuf, String> {
    use ::windows::Win32::System::Diagnostics::Debug::{MiniDumpWithThreadInfo, MiniDumpWriteDump};
    use ::windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};
    use std::os::windows::io::AsRawHandle;
    let path = std::env::temp_dir().join(format!(
        "{}-{}.dmp",
        name.replace("::", "-"),
        std::process::id()
    ));
    let file = std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // SAFETY: the file stays open during the call, and the handles of this process are valid.
    unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            ::windows::Win32::Foundation::HANDLE(file.as_raw_handle()),
            MiniDumpWithThreadInfo,
            None,
            None,
            None,
        )
    }
    .map_err(|e| format!("MiniDumpWriteDump into {}: {e}", path.display()))?;
    Ok(path)
}

/// Calls call with token and ends the wait of token once TEST_TIME passed, unless call returned before.
pub(crate) fn in_test_time<T>(token: u64, call: impl FnOnce(u64) -> T) -> T {
    let (returned, waited) = mpsc::channel::<()>();
    let timer = std::thread::spawn(move || {
        if waited.recv_timeout(TEST_TIME) == Err(mpsc::RecvTimeoutError::Timeout) {
            end_wait(
                token,
                &format!("the test time of {} s", TEST_TIME.as_secs()),
            );
        }
    });
    let answer = call(token);
    drop(returned);
    timer.join().expect("the timer of the test time");
    answer
}

/// The colours of the windows of the capture tests, as COLORREF (0x00BBGGRR) for their brushes.
pub(crate) const TEST_RED: u32 = 0x0000_00FF;
const TEST_BLUE: u32 = 0x00FF_0000;
const TEST_GREEN: u32 = 0x0000_FF00;

/// Runs the UI thread of the tasks on a thread of its own with a message loop, as the framework runs it.
pub(crate) fn start_test_ui_thread() {
    static STARTED: OnceLock<Result<(), String>> = OnceLock::new();
    let started = STARTED.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        crate::routine::spawn_named("test-ui-thread", move || {
            let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                .ok()
                .map_err(|e| format!("COM: {e}"))
                .and_then(|()| start_task_window());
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
pub(crate) fn on_ui<T: Send + 'static>(task: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, receiver) = mpsc::channel();
    post(Box::new(move || {
        sender.send(task()).expect("the test waits for the task");
    }))
    .expect("the UI thread takes the task");
    receiver.recv_timeout(WAIT).expect("the UI task ran")
}

unsafe extern "system" fn colour_window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// The name of a window class whose windows the system fills with colour, registered on first use, as UTF-16 with its end.
fn colour_class(colour: u32) -> Vec<u16> {
    static REGISTERED: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    let name: Vec<u16> = format!("soksak-capture-{colour:06x}")
        .encode_utf16()
        .chain([0])
        .collect();
    let mut registered = lock(REGISTERED.get_or_init(Mutex::default));
    if registered.insert(colour) {
        let instance =
            unsafe { GetModuleHandleW(PCWSTR::null()) }.expect("the module of the process");
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(colour_window_proc),
            hInstance: instance.into(),
            hbrBackground: unsafe { CreateSolidBrush(COLORREF(colour)) },
            lpszClassName: PCWSTR(name.as_ptr()),
            ..Default::default()
        };
        assert_ne!(
            unsafe { RegisterClassExW(&class) },
            0,
            "the window class {colour:06x}"
        );
    }
    name
}

/// Creates a window of the UI thread filled with colour, with the style and the place (x, y, width, height) given in pixels of the
/// screen, or in pixels of the client area of parent for a child window. The thread is aware of the DPI of each monitor while it
/// creates the window, so the window counts in pixels of the screen, as the frames do. Call it on the UI thread.
pub(crate) fn colour_window(
    colour: u32,
    style: WINDOW_STYLE,
    parent: Option<Handle>,
    (x, y, width, height): (i32, i32, i32, i32),
) -> Handle {
    let class = colour_class(colour);
    in_pixels(|| {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class.as_ptr()),
                PCWSTR::null(),
                style,
                x,
                y,
                width,
                height,
                parent.map(hwnd),
                None,
                None,
                None,
            )
        }
        .map(|window| window.0 as Handle)
        .map_err(|e| format!("the window {colour:06x}: {e}"))
    })
    .expect("the test window")
}

/// The point (x, y) of the client area of window in pixels of the screen. Call it on the UI thread.
pub(crate) fn client_point(window: Handle, x: i32, y: i32) -> POINT {
    in_pixels(|| {
        let mut point = POINT { x, y };
        if unsafe { ClientToScreen(hwnd(window), &mut point) }.as_bool() {
            Ok(point)
        } else {
            Err(format!("the point of window {window:#x}"))
        }
    })
    .expect("the client point")
}

/// Destroys a test window that still exists. Call it on the UI thread.
pub(crate) fn destroy(window: Handle) {
    if unsafe { IsWindow(Some(hwnd(window))) }.as_bool() {
        unsafe { DestroyWindow(hwnd(window)) }.expect("the test window is destroyed");
    }
}

/// A red top-level window with a blue child window over its client area, and a green window that it owns over its client area, all
/// on the screen and drawn. Its drop destroys them.
pub(crate) struct ColourWindows {
    pub(crate) window: Handle,
    pub(crate) owned: Handle,
}

impl Drop for ColourWindows {
    fn drop(&mut self) {
        let (window, owned) = (self.window, self.owned);
        on_ui(move || {
            destroy(owned);
            destroy(window);
        });
    }
}

/// Creates the windows of ColourWindows on the UI thread, draws them and waits until the desktop window manager composed them.
pub(crate) fn show_colour_windows() -> ColourWindows {
    start_test_ui_thread();
    let (window, owned) = on_ui(|| {
        let window = colour_window(
            TEST_RED,
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            None,
            (120, 120, 480, 360),
        );
        colour_window(
            TEST_BLUE,
            WS_CHILD | WS_VISIBLE,
            Some(window),
            (20, 20, 120, 90),
        );
        let origin = client_point(window, 240, 60);
        let owned = colour_window(
            TEST_GREEN,
            WS_POPUP | WS_VISIBLE,
            Some(window),
            (origin.x, origin.y, 140, 100),
        );
        for each in [window, owned] {
            assert!(
                unsafe {
                    RedrawWindow(
                        Some(hwnd(each)),
                        None,
                        None,
                        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
                    )
                }
                .as_bool(),
                "the window {each:#x} is drawn"
            );
        }
        (window, owned)
    });
    let shown = ColourWindows { window, owned };
    unsafe { DwmFlush() }.expect("the desktop window manager composes the windows");
    shown
}

/// The RGBA samples of a PNG with their width, and the ICC profile that it names.
fn decode(data: &[u8]) -> (Vec<u8>, usize, usize, Option<Vec<u8>>) {
    let mut reader = png::Decoder::new(Cursor::new(data))
        .read_info()
        .expect("the PNG has a header");
    let profile = reader
        .info()
        .icc_profile
        .as_ref()
        .map(|profile| profile.to_vec());
    let mut samples = vec![0; reader.output_buffer_size().expect("the PNG has a size")];
    let frame = reader.next_frame(&mut samples).expect("the PNG has pixels");
    samples.truncate(frame.buffer_size());
    // An opaque still is an RGB PNG, whose pixels are read with the alpha 255.
    if frame.color_type == png::ColorType::Rgb {
        let (pixels, _) = samples.as_chunks::<3>();
        samples = pixels
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect();
    }
    (
        samples,
        frame.width as usize,
        frame.height as usize,
        profile,
    )
}

// A still holds the pixels of the window as the desktop window manager composed them: its client area, the child window over it and
// the window that it owns over it, each with its colour, and the PNG names the colour space of the display by its ICC profile.
// contract: platform.windows.capture.still-holds-the-composed-window
#[test]
fn a_still_holds_the_window_its_child_window_and_its_owned_window() {
    let _desktop = hold_desktop();
    within_deadline(move || {
        let shown = show_colour_windows();
        let folder = tempfile::tempdir().expect("a test folder");
        let path = folder.path().join("window.png");
        in_test_time(TEST_TOKENS.fetch_add(1, Ordering::Relaxed), |token| {
            capture_still(shown.window as isize, &path.to_string_lossy(), token)
        })
        .expect("the still");
        let data = std::fs::read(&path).expect("the still file");
        let (samples, width, height, named) = decode(&data);
        let (window, owned) = (shown.window, shown.owned);
        let (area, points) = on_ui(move || {
            let area = union(
                &frame_bounds(window).expect("the window bounds"),
                &frame_bounds(owned).expect("the owned bounds"),
            );
            let points = [
                client_point(window, 60, 200),
                client_point(window, 80, 65),
                client_point(owned, 70, 50),
            ];
            (area, points)
        });
        assert_eq!(
            (width, height),
            (
                (area.right - area.left) as usize,
                (area.bottom - area.top) as usize
            ),
            "the still holds the pixels of the windows"
        );
        for (point, want) in
            points
                .iter()
                .zip([[255, 0, 0, 255], [0, 0, 255, 255], [0, 255, 0, 255]])
        {
            let at = ((point.y - area.top) as usize * width + (point.x - area.left) as usize) * 4;
            assert_eq!(samples[at..at + 4], want, "the pixel at {point:?}");
        }
        let profile = display_profile(shown.window).expect("the profile of the display");
        assert_eq!(
            named,
            Some(profile),
            "the still names the profile of the display"
        );
    });
}

// contract: platform.windows.capture.still-holds-the-composed-window
#[test]
fn the_window_numbers_are_the_window_and_the_windows_that_it_owns() {
    let _desktop = hold_desktop();
    let shown = show_colour_windows();
    let window = shown.window;
    let numbers = on_ui(move || numbers_of(window)).expect("the window numbers");
    assert_eq!(numbers, [shown.window as isize, shown.owned as isize]);
}

// The owner chain ends at a window without an owner, also while the thread holds the last error of an earlier call, which GetWindow
// keeps for such a window, and at a window that is gone, which no window owns.
// contract: platform.windows.capture.still-holds-the-composed-window
#[test]
fn the_owner_chain_ends_at_a_window_without_an_owner_and_at_a_window_that_is_gone() {
    let _desktop = hold_desktop();
    let shown = show_colour_windows();
    let (window, owned) = (shown.window, shown.owned);
    let answers = on_ui(move || {
        // SAFETY: SetLastError only writes the error of this thread.
        unsafe { SetLastError(WIN32_ERROR(5)) };
        let unowned = owned_by(hwnd(window), hwnd(owned));
        let held = owned_by(hwnd(owned), hwnd(window));
        let gone = colour_window(TEST_RED, WS_OVERLAPPEDWINDOW, None, (120, 120, 200, 150));
        destroy(gone);
        (unowned, held, owned_by(hwnd(gone), hwnd(window)))
    });
    assert_eq!(answers, (Ok(false), Ok(true), Ok(false)));
}

// contract: platform.windows.capture.still-of-a-window-off-the-screen-is-refused
#[test]
fn a_still_of_a_window_that_is_not_on_the_screen_is_refused() {
    let _desktop = hold_desktop();
    within_deadline(move || {
        start_test_ui_thread();
        let window =
            on_ui(|| colour_window(TEST_RED, WS_OVERLAPPEDWINDOW, None, (120, 120, 200, 150)));
        let folder = tempfile::tempdir().expect("a test folder");
        let path = folder.path().join("window.png");
        let refused = in_test_time(TEST_TOKENS.fetch_add(1, Ordering::Relaxed), |token| {
            capture_still(window as isize, &path.to_string_lossy(), token)
        });
        on_ui(move || destroy(window));
        assert_eq!(
            refused,
            Err(format!(
                "still capture failed: window {window} is not on screen"
            ))
        );
        assert!(!path.exists(), "the refused still left a file");
    });
}

/// Sets the extended style of window and reads it back. Call it on the UI thread.
fn set_extended_style(window: Handle, style: u32) {
    // SetWindowLongPtrW answers the earlier style, which may be 0, so the test reads the style back.
    unsafe { SetWindowLongPtrW(hwnd(window), GWL_EXSTYLE, style as isize) };
    let set = unsafe { GetWindowLongPtrW(hwnd(window), GWL_EXSTYLE) } as u32;
    assert_eq!(
        set & style,
        style,
        "the extended style of window {window:#x}"
    );
}

// Windows.Graphics.Capture takes a window without an owner or with WS_EX_APPWINDOW, and the still prints an owned window and a tool
// window, which CreateForWindow refuses.
// contract: platform.windows.capture.still-holds-the-composed-window
#[test]
fn the_still_prints_the_windows_that_the_capture_does_not_take() {
    let _desktop = hold_desktop();
    within_deadline(move || {
        let shown = show_colour_windows();
        let (window, owned) = (shown.window, shown.owned);
        let (framed, windows) = on_ui(move || {
            let app_window = colour_window(
                TEST_GREEN,
                WS_POPUP | WS_VISIBLE,
                Some(window),
                (0, 0, 40, 40),
            );
            set_extended_style(app_window, WS_EX_APPWINDOW.0);
            let tool_window = colour_window(TEST_BLUE, WS_POPUP | WS_VISIBLE, None, (0, 0, 40, 40));
            set_extended_style(tool_window, WS_EX_TOOLWINDOW.0);
            let framed =
                [window, owned, app_window, tool_window].map(|each| framed_window(hwnd(each)));
            (framed, [app_window, tool_window])
        });
        on_ui(move || windows.into_iter().for_each(destroy));
        assert_eq!(
            framed,
            [true, false, true, false],
            "framed: window, owned, owned app window, tool window"
        );
        let picture = printed_picture(owned).expect("the print of the owned window");
        let center = (picture.height / 2 * picture.width + picture.width / 2) * 4;
        assert_eq!(
            picture.pixels[center..center + 4],
            [0, 255, 0, 255],
            "the centre of the owned window"
        );
    });
}

// The desktop window manager composes no frame of a minimized window, so the still of a window that left the screen after the still
// chose it waits for a first frame that does not come; the end of the request of the still ends that wait, and the still answers
// the end and the reason.
// contract: platform.windows.capture.still-ends-with-its-request
#[test]
fn a_still_of_a_window_that_left_the_screen_answers_the_end_of_its_request() {
    let _desktop = hold_desktop();
    within_deadline(move || {
        start_test_ui_thread();
        let window = on_ui(|| {
            colour_window(
                TEST_RED,
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                None,
                (120, 120, 200, 150),
            )
        });
        let area = on_ui(move || frame_bounds(window)).expect("the window bounds");
        let minimized = on_ui(move || {
            // ShowWindow answers whether the window was visible before, which the test does not judge.
            let _was_visible = unsafe { ShowWindow(hwnd(window), SW_MINIMIZE) };
            unsafe { IsIconic(hwnd(window)) }.as_bool()
        });
        assert!(minimized, "the window {window:#x} is minimized");
        let folder = tempfile::tempdir().expect("a test folder");
        let path = folder.path().join("window.png");
        let target = path.to_string_lossy().into_owned();
        let token = TEST_TOKENS.fetch_add(1, Ordering::Relaxed);
        let still = std::thread::spawn(move || {
            answer_still(window, token, |token| {
                still_of(window, &[window], &area, &target, token)
            })
        });
        end_wait(token, "the end of the test request");
        let answer = still.join().expect("the still answers");
        on_ui(move || destroy(window));
        assert_eq!(
            answer,
            Err(format!(
                "still capture did not answer before the end of the test request: window {window} left the screen before its first frame"
            ))
        );
        assert!(!path.exists(), "the ended still left a file");
    });
}
