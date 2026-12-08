//! The native test windows of the Rust host tests on Windows (docs/spec/hosts.md#windows-state). Windows has no native test library,
//! so the support creates its test windows through the Windows API, as the native test interface of the Go host tests does
//! (packages/host/go/tests/platform/windows/window.go). The windows belong to the main thread of the test process, which is the UI
//! thread of the platform.

use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, IsWindow, RegisterClassExW,
    SM_CXVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SIZE, WNDCLASSEXW,
};
use windows::core::w;

/// The class of the test windows, whose window procedure is window_procedure.
const CLASS: windows::core::PCWSTR = w!("soksak-test-window");

/// Registers the class of the test windows once.
fn register_class() -> Result<(), String> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            // SAFETY: a null name asks for the module of the process.
            let module = unsafe { GetModuleHandleW(None) }
                .map_err(|error| format!("the module of the test windows: {error}"))?;
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_procedure),
                hInstance: module.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            // SAFETY: the class names a window procedure of the process for its whole life.
            if unsafe { RegisterClassExW(&class) } == 0 {
                return Err(format!(
                    "the class of the test windows: {}",
                    windows::core::Error::from_thread()
                ));
            }
            Ok(())
        })
        .clone()
}

/// The window procedure of the test windows: the main page of a window follows the size of its client area, as the web view of a
/// framework does, and every message goes on to DefWindowProcW.
unsafe extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_SIZE {
        super::main_page::resize(window);
    }
    // SAFETY: the arguments are those of the message.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Creates a test window of the style with a client area of width by height points at the scale of the window, on the calling
/// thread, which is the main thread. The window starts to the right of the virtual screen, the bounding rectangle of every display, so
/// no part of it lies on a display, and it is shown without activation when shown is set.
pub fn create(width: f64, height: f64, style: WINDOW_STYLE, shown: bool) -> Result<HWND, String> {
    if !width.is_finite() || width <= 0.0 || !height.is_finite() || height <= 0.0 {
        return Err("the size of a test window must be positive and finite".to_string());
    }
    register_class()?;
    // SAFETY: a null name asks for the module of the process.
    let module = unsafe { GetModuleHandleW(None) }
        .map_err(|error| format!("the module of the test windows: {error}"))?;
    // SAFETY: the indices exist on every Windows.
    let (left, span, top) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
        )
    };
    let (x, y) = (left + span + 100, top);
    // SAFETY: the class is registered, and the window belongs to the calling thread.
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("soksak native test window"),
            style,
            x,
            y,
            1,
            1,
            None,
            None,
            Some(module.into()),
            None,
        )
    }
    .map_err(|error| format!("CreateWindowExW: {error}"))?;
    let placed = (|| {
        // SAFETY: the window was just created.
        let dpi = unsafe { GetDpiForWindow(window) };
        if dpi == 0 {
            return Err(format!("the window {:#x} has no DPI", window.0 as usize));
        }
        let scale = f64::from(dpi) / 96.0;
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: (width * scale).round() as i32,
            bottom: (height * scale).round() as i32,
        };
        // SAFETY: the frame is a RECT that the call adjusts.
        unsafe { AdjustWindowRectExForDpi(&mut frame, style, false, WINDOW_EX_STYLE(0), dpi) }
            .map_err(|error| format!("AdjustWindowRectExForDpi: {error}"))?;
        let mut flags = SWP_NOZORDER | SWP_NOACTIVATE;
        if shown {
            flags |= SWP_SHOWWINDOW;
        }
        // SAFETY: the window belongs to the calling thread.
        unsafe {
            SetWindowPos(
                window,
                None,
                x,
                y,
                frame.right - frame.left,
                frame.bottom - frame.top,
                flags,
            )
        }
        .map_err(|error| format!("SetWindowPos: {error}"))
    })();
    match placed {
        Ok(()) => Ok(window),
        Err(error) => Err(match destroy(window) {
            Ok(()) => error,
            Err(destroyed) => format!("{error}; {destroyed}"),
        }),
    }
}

/// Destroys a test window on the calling thread, which created it. A window that a test destroyed already, such as a test of the
/// close of a window, is gone and needs nothing.
pub fn destroy(window: HWND) -> Result<(), String> {
    // SAFETY: IsWindow answers whether the handle names a window.
    if !unsafe { IsWindow(Some(window)) }.as_bool() {
        return Ok(());
    }
    // SAFETY: the window belongs to the calling thread.
    unsafe { DestroyWindow(window) }
        .map_err(|error| format!("DestroyWindow {:#x}: {error}", window.0 as usize))
}
