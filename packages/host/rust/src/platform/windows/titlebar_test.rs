use super::*;

use std::cell::RefCell;

use ::windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromWindow};
use ::windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, SendMessageW, SetWindowLongPtrW, WS_POPUP,
};

use crate::platform::windows::window::tests::{TestWindow, hold_desktop, show_transparent};

/// A test window without a caption at frame, in pixels.
fn popup_window(frame: RECT) -> TestWindow {
    let window = TestWindow::new();
    unsafe { SetWindowLongPtrW(window.0, GWL_STYLE, WS_POPUP.0 as isize) };
    unsafe {
        SetWindowPos(
            window.0,
            None,
            frame.left,
            frame.top,
            frame.right - frame.left,
            frame.bottom - frame.top,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
    }
    .expect("the test window was not placed");
    window
}

/// The lParam of a hit test at the screen point (x, y).
fn screen_pixel(x: i32, y: i32) -> LPARAM {
    LPARAM((x as u16 as isize) | ((y as u16 as isize) << 16))
}

// contract: platform.windows.titlebar.page-sets-the-height
#[test]
fn the_titlebar_refuses_a_height_outside_its_range() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    for height in [31.0, 201.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            set_titlebar_height(window.handle(), height),
            Err("title bar height must be a finite number from 32 through 200 points".to_string()),
            "height {height}"
        );
    }
}

// contract: platform.windows.titlebar.page-sets-the-height
#[test]
fn the_first_row_of_the_page_covers_the_titlebar() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let before = titlebar_height(window.handle()).expect("no caption of the system");
    assert!(before > 0.0);
    assert_eq!(set_titlebar_height(window.handle(), 48.0), Ok(()));
    assert_eq!(titlebar_height(window.handle()), Ok(48.0));
    let frame = frame_of(window.0).expect("no frame");
    let mut client = RECT::default();
    unsafe { GetClientRect(window.0, &mut client) }.expect("no client area");
    assert_eq!(
        (client.right, client.bottom),
        (frame.right - frame.left, frame.bottom - frame.top),
        "the client area is not the whole window"
    );
    let row = (48.0 * scale(window.0).expect("no scale")).round() as i32;
    let middle = (frame.left + frame.right) / 2;
    let border = frame_thickness(window.0);
    for (x, y, want) in [
        (middle, frame.top + row / 2, HTCAPTION),
        (middle, frame.top + row + 4, HTCLIENT),
        (frame.left, frame.top + row + 4, HTLEFT),
        (frame.right - 1, frame.bottom - 1, HTBOTTOMRIGHT),
        (middle, frame.top + border / 2, HTTOP),
    ] {
        // The hit test of a point that no caption button holds; DwmDefWindowProc answers the points of the buttons.
        let got = unsafe { SendMessageW(window.0, WM_NCHITTEST, None, Some(screen_pixel(x, y))) };
        assert_eq!(got.0 as u32, want, "hit test at {x}, {y}");
    }
}

// contract: platform.windows.titlebar.controls-are-the-system-buttons
#[test]
fn the_controls_are_the_caption_buttons_of_the_system() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    show_transparent(&window);
    assert_eq!(set_titlebar_height(window.handle(), 40.0), Ok(()));
    let (x, _, width, height) = window_controls(window.handle()).expect("no controls");
    let mut client = RECT::default();
    unsafe { GetClientRect(window.0, &mut client) }.expect("no client area");
    let content = f64::from(client.right) / scale(window.0).expect("no scale");
    assert!(width > 0.0 && height > 0.0, "controls of no size");
    assert!(
        x >= content / 2.0 && x + width <= content + 1.0,
        "controls at {x} of {width} in {content}"
    );
}

// contract: platform.windows.titlebar.full-screen-and-no-caption
#[test]
fn a_window_in_full_screen_keeps_no_titlebar() {
    let _desktop = hold_desktop();
    let probe = TestWindow::new();
    let monitor = unsafe { MonitorFromWindow(probe.0, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    assert!(unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool());
    let full = popup_window(info.rcMonitor);
    assert_eq!(set_titlebar_height(full.handle(), 40.0), Ok(()));
    assert_eq!(titlebar_height(full.handle()), Ok(0.0));
    let small = popup_window(RECT {
        left: info.rcMonitor.left,
        top: info.rcMonitor.top,
        right: info.rcMonitor.left + 100,
        bottom: info.rcMonitor.top + 100,
    });
    assert_eq!(
        set_titlebar_height(small.handle(), 40.0),
        Err(NO_TITLEBAR.to_string())
    );
    assert_eq!(
        titlebar_height(small.handle()),
        Err(NO_TITLEBAR.to_string())
    );
}

// contract: platform.windows.titlebar.start-page-sets-the-height
#[test]
fn the_start_page_sets_the_titlebar() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let answers = std::rc::Rc::new(RefCell::new(Vec::new()));
    let noting = answers.clone();
    let ready = move || {
        let noting = noting.clone();
        Box::new(move |result: Result<(), String>| noting.borrow_mut().push(result.is_ok()))
            as Box<dyn Fn(Result<(), String>)>
    };
    assert_eq!(
        start_page_titlebar(window.handle(), 1, 44.0, ready()),
        Ok(())
    );
    assert_eq!(
        start_page_titlebar(window.handle(), 2, 10.0, ready()),
        Ok(())
    );
    assert_eq!(*answers.borrow(), [true, false]);
    assert_eq!(titlebar_height(window.handle()), Ok(44.0));
}

/// A shown child window of window over its whole client area, as the window of a web view lies over it.
fn covering_child(window: &TestWindow) -> HWND {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, WINDOW_EX_STYLE, WS_CHILD, WS_VISIBLE,
    };
    let mut client = RECT::default();
    unsafe { GetClientRect(window.0, &mut client) }.expect("no client area");
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            ::windows::core::w!("STATIC"),
            None,
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            client.right,
            client.bottom,
            Some(window.0),
            None,
            None,
            None,
        )
    }
    .expect("the test child window was not created")
}

/// Whether the region of child holds the screen point (x, y).
fn holds(child: HWND, x: i32, y: i32) -> bool {
    use ::windows::Win32::Graphics::Gdi::{GetWindowRgn, PtInRegion};
    let region = unsafe { CreateRectRgn(0, 0, 0, 0) };
    let kind = unsafe { GetWindowRgn(child, region) };
    let frame = frame_of(child).expect("no frame");
    let inside = unsafe { PtInRegion(region, x - frame.left, y - frame.top) }.as_bool();
    delete_region(region);
    assert_ne!(kind, RGN_ERROR, "the child window has no region");
    inside
}

// contract: platform.windows.titlebar.children-leave-the-buttons-uncovered
#[test]
fn the_child_windows_leave_the_caption_buttons_uncovered() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    show_transparent(&window);
    let before = covering_child(&window);
    assert_eq!(set_titlebar_height(window.handle(), 40.0), Ok(()));
    // A child window that the framework adds after the set, as the window of a WebView2, leaves the buttons uncovered too.
    let after = covering_child(&window);
    let buttons = caption_buttons_on_screen(window.0).expect("no caption buttons");
    let (centre_x, centre_y) = (
        (buttons.left + buttons.right) / 2,
        (buttons.top + buttons.bottom) / 2,
    );
    for child in [before, after] {
        assert!(
            !holds(child, centre_x, centre_y),
            "a child window covers the caption buttons"
        );
        // The points beside the buttons in their row and at the bottom of the child stay in the child; the child keeps the size that
        // it had at its creation, so the points are taken in its own frame.
        let own = frame_of(child).expect("no frame of the child");
        assert!(
            holds(child, buttons.left - 4, centre_y) && holds(child, own.left + 4, own.bottom - 4),
            "a child window leaves out more than the caption buttons"
        );
    }
}
