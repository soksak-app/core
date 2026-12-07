use super::*;

use ::windows::Win32::Graphics::Gdi::ClientToScreen;
use ::windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GW_CHILD, GW_HWNDNEXT, GetWindow, GetWindowRect, SetWindowLongPtrW,
    WS_OVERLAPPEDWINDOW,
};

use super::super::titlebar::{set_titlebar_height, window_controls};
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

/// The lParam of a hit test at the screen point (x, y).
fn screen_pixel(x: i32, y: i32) -> LPARAM {
    LPARAM((x as u16 as isize) | ((y as u16 as isize) << 16))
}

/// The frame of window in screen pixels.
fn window_frame(window: HWND) -> Result<RECT, String> {
    let mut frame = RECT::default();
    unsafe { GetWindowRect(window, &mut frame) }.map_err(|e| format!("frame: {e}"))?;
    Ok(frame)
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
    let frame = window_frame(child).expect("no frame of the child");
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
    let frame = window_frame(window_buttons_of(window)).expect("no frame of the buttons");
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
