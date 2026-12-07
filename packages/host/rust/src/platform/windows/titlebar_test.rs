use super::*;

use std::cell::RefCell;

use ::windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromWindow};
use ::windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_CHILD, GW_HWNDNEXT, GWL_EXSTYLE, GetClientRect, GetWindow, HTCLOSE,
    HTMAXBUTTON, HTMINBUTTON, SendMessageW, SetWindowLongPtrW, WS_EX_LAYERED, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_OVERLAPPEDWINDOW, WS_POPUP,
};

use super::super::window_buttons::{BUTTON_WIDTH, CLASS, render_buttons, set_buttons_dark};
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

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
        // The hit test of the window; the window of the buttons answers the points of the buttons.
        let got = unsafe { SendMessageW(window.0, WM_NCHITTEST, None, Some(screen_pixel(x, y))) };
        assert_eq!(got.0 as u32, want, "hit test at {x}, {y}");
    }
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

/// The window of the window buttons of window.
fn window_buttons_of(window: HWND) -> HWND {
    // default: FindWindowExW fails when window has no child window of the class, which the test reports.
    unsafe { FindWindowExW(Some(window), None, CLASS, None) }
        .expect("the window has no window of the class of the window buttons")
}

/// The child windows of parent from the top of their order.
fn children_from_top(parent: HWND) -> Vec<HWND> {
    let mut children = Vec::new();
    // default: GetWindow answers a null window, which windows reports as an error, after the last child window.
    let mut child = unsafe { GetWindow(parent, GW_CHILD) }.ok();
    while let Some(current) = child {
        children.push(current);
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    children
}

/// The frame of the child window child in the client pixels of window.
fn client_frame(window: HWND, child: HWND) -> RECT {
    let frame = frame_of(child).expect("no frame of the child");
    let mut origin = POINT::default();
    assert!(
        unsafe { ClientToScreen(window, &mut origin) }.as_bool(),
        "no client origin"
    );
    RECT {
        left: frame.left - origin.x,
        top: frame.top - origin.y,
        right: frame.right - origin.x,
        bottom: frame.bottom - origin.y,
    }
}

// The window buttons fill the title bar at its right end above the other child windows, one button of 46 points for each command of
// the window, and the window controls are their room (docs/spec/hosts.md#window-buttons).
// contract: platform.windows.titlebar.buttons-fill-the-title-bar
#[test]
fn the_window_buttons_fill_the_titlebar() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let content = TestWindow::child_of(&window);
    let scale = scale(window.0).expect("no scale");
    let without_boxes = WS_OVERLAPPEDWINDOW.0 & !(WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
    for (height, style, count) in [
        (40.0, WS_OVERLAPPEDWINDOW.0, 3),
        (56.0, WS_OVERLAPPEDWINDOW.0, 3),
        (40.0, without_boxes, 1),
    ] {
        unsafe { SetWindowLongPtrW(window.0, GWL_STYLE, style as isize) };
        assert_eq!(set_titlebar_height(window.handle(), height), Ok(()));
        let mut client = RECT::default();
        unsafe { GetClientRect(window.0, &mut client) }.expect("no client area");
        let buttons = window_buttons_of(window.0);
        let extended = unsafe { GetWindowLongPtrW(buttons, GWL_EXSTYLE) } as u32;
        assert_ne!(
            extended & WS_EX_LAYERED.0,
            0,
            "the window buttons have the extended style {extended:#x}, want a layered window"
        );
        assert_eq!(
            children_from_top(window.0),
            [buttons, content.0],
            "the buttons are not above the content"
        );
        let width = (BUTTON_WIDTH * scale).round() as i32 * count;
        let row = (height * scale).round() as i32;
        let want = RECT {
            left: client.right - width,
            top: 0,
            right: client.right,
            bottom: row,
        };
        assert_eq!(
            client_frame(window.0, buttons),
            want,
            "a title bar of {height} with {count} buttons"
        );
        assert_eq!(
            window_controls(window.handle()),
            Ok((
                f64::from(client.right - width) / scale,
                0.0,
                f64::from(width) / scale,
                f64::from(row) / scale
            )),
            "the window controls of a title bar of {height} are not the room of the buttons"
        );
    }
}

/// The centres of the window buttons of window in screen pixels, from the left to the right.
fn button_centres(window: HWND, count: i32) -> Vec<(i32, i32)> {
    let frame = frame_of(window_buttons_of(window)).expect("no frame of the buttons");
    let each = (frame.right - frame.left) / count;
    (0..count)
        .map(|index| {
            (
                frame.left + index * each + each / 2,
                (frame.top + frame.bottom) / 2,
            )
        })
        .collect()
}

// The window buttons answer the hit test of minimize, maximize and close, which brings the Snap layouts of Windows 11 over the maximize
// button and the commands of the buttons.
// contract: platform.windows.titlebar.buttons-answer-their-hit-test
#[test]
fn the_window_buttons_answer_the_hit_test_of_their_commands() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    assert_eq!(set_titlebar_height(window.handle(), 40.0), Ok(()));
    let buttons = window_buttons_of(window.0);
    for ((x, y), want) in
        button_centres(window.0, 3)
            .into_iter()
            .zip([HTMINBUTTON, HTMAXBUTTON, HTCLOSE])
    {
        let got = unsafe { SendMessageW(buttons, WM_NCHITTEST, None, Some(screen_pixel(x, y))) };
        assert_eq!(got.0 as u32, want, "the hit test of the button at {x}, {y}");
    }
}

// The window buttons draw their glyphs in the text colour of the scheme of the page on a backplate that keeps the alpha 1, so the
// window of the buttons takes the pointer over each of their pixels.
// contract: platform.windows.titlebar.buttons-take-the-scheme
#[test]
fn the_window_buttons_take_the_scheme_of_the_page() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    assert_eq!(set_titlebar_height(window.handle(), 40.0), Ok(()));
    for dark in [true, false, true] {
        assert_eq!(set_buttons_dark(window.handle(), dark), Ok(()));
        let (pixels, width, height) = render_buttons(window.0).expect("the buttons were not drawn");
        let mut glyph = 0;
        for y in 0..height {
            for x in 0..width / 3 {
                let pixel = pixels[(y * width + x) as usize];
                let (alpha, red, green, blue) = (
                    pixel >> 24,
                    pixel >> 16 & 0xFF,
                    pixel >> 8 & 0xFF,
                    pixel & 0xFF,
                );
                assert_ne!(
                    alpha, 0,
                    "the pixel {x}, {y} of the buttons has the alpha 0, which takes no pointer"
                );
                // The glyphs of an inactive window, as the hidden test window is, have the alpha 0x72 where they cover a pixel.
                if alpha < 0x40 {
                    continue;
                }
                glyph += 1;
                // The pixels are premultiplied: white has each channel at the alpha, black at 0.
                let wrong = if dark {
                    red + 2 < alpha || green + 2 < alpha || blue + 2 < alpha
                } else {
                    red > 2 || green > 2 || blue > 2
                };
                assert!(
                    !wrong,
                    "the glyph pixel {x}, {y} of the scheme dark {dark} is {pixel:#010x}, want {}",
                    if dark { "white" } else { "black" }
                );
            }
        }
        assert!(
            glyph > 0,
            "the minimize button of the scheme dark {dark} holds no glyph pixel"
        );
    }
}
