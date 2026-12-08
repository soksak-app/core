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

/// SS_NOTIFY (winuser.h), with which a static control answers the hit test of its client area instead of HTTRANSPARENT.
#[cfg(feature = "diagnostics")]
const NOTIFY: ::windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE =
    ::windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(0x100);

/// A shown top-level window of the extended style extended at frame, in screen pixels, that answers the hit test of its client area, so
/// a probe finds it at its points.
#[cfg(feature = "diagnostics")]
fn shown_window(
    extended: ::windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
    frame: RECT,
) -> TestWindow {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, SW_SHOWNOACTIVATE, ShowWindow, WS_POPUP,
    };
    let window = unsafe {
        CreateWindowExW(
            extended,
            ::windows::core::w!("STATIC"),
            ::windows::core::w!("soksak test window"),
            WS_POPUP | NOTIFY,
            frame.left,
            frame.top,
            frame.right - frame.left,
            frame.bottom - frame.top,
            None,
            None,
            None,
            None,
        )
    }
    .expect("the test window was not created");
    let window = TestWindow(window);
    let _was_shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
    window
}

/// The color of the pixel at, a point of the screen, in the picture of window that Windows.Graphics.Capture takes on device: the
/// picture that the desktop window manager composes for the window with its child windows. Unlike a read of the screen, it needs no
/// input desktop, so a screen saver that takes the input changes nothing in it.
#[cfg(feature = "diagnostics")]
fn captured_color(
    device: &std::sync::Arc<super::super::capture::CaptureDevice>,
    window: HWND,
    at: POINT,
) -> [u8; 3] {
    use super::super::capture::{WindowSource, frame_bounds};
    use std::time::{Duration, Instant};

    let handle = window.0 as Handle;
    let mut source = WindowSource::open(device, handle).expect("the capture of the test window");
    // The picture waits for the next frame of the window, which the capture delivers, with no end of its own: the runner of the
    // tests ends a test beyond its limit.
    let picture = source.picture(&|| None);
    let bounds = frame_bounds(handle);
    source
        .release()
        .expect("the capture of the test window was not released");
    let picture = picture.expect("the picture of the test window");
    // The picture starts at the frame bounds of the window, as a still places it on the screen.
    let bounds = bounds.expect("the frame bounds of the test window");
    let (x, y) = (at.x - bounds.left, at.y - bounds.top);
    assert!(
        x >= 0 && y >= 0 && (x as usize) < picture.width && (y as usize) < picture.height,
        "the point {at:?} lies outside the picture of {}×{} pixels at {bounds:?}",
        picture.width,
        picture.height
    );
    // B, G, R and A, premultiplied, so an opaque pixel holds its color.
    let pixel = (y as usize * picture.width + x as usize) * 4;
    [
        picture.pixels[pixel + 2],
        picture.pixels[pixel + 1],
        picture.pixels[pixel],
    ]
}

// The measurement that decides how the window buttons show in a window without a redirection bitmap, as GPUI creates its windows
// (docs/spec/hosts.md#window-buttons): a layered child window that UpdateLayeredWindow gives opaque red pixels shows them in the
// composed picture of a top-level window with WS_EX_NOREDIRECTIONBITMAP as it does in that of a window with a redirection bitmap. GPUI
// draws its window through a DirectComposition target below the child windows (CreateTargetForHwnd with topmost false), so a child
// that shows here shows over the drawing of GPUI. When the red does not show over the window without a redirection bitmap, the Rust
// layer draws the buttons through DirectComposition instead. The test reads the picture of the window through Windows.Graphics.Capture,
// as a still does, and not the screen, which shows no window of the test while a screen saver takes the input.
// The capture of a window exists only in diagnostic builds, so the measurement runs with the feature diagnostics.
// contract: platform.windows.titlebar.buttons-fill-the-title-bar
#[cfg(feature = "diagnostics")]
#[test]
fn a_layered_child_window_shows_its_pixels_in_a_window_without_a_redirection_bitmap() {
    use ::windows::Win32::Foundation::{COLORREF, SIZE};
    use ::windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
    use ::windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, ULW_ALPHA, UpdateLayeredWindow, WINDOW_EX_STYLE, WS_CHILD, WS_EX_LAYERED,
        WS_EX_NOREDIRECTIONBITMAP, WS_VISIBLE,
    };
    use std::time::{Duration, Instant};

    use super::super::capture::CaptureDevice;
    use super::super::surface::tests::{near, run_messages_for};

    const RED: [u8; 3] = [255, 0, 0];
    const WIDTH: i32 = 138;
    const HEIGHT: i32 = 40;
    let _desktop = hold_desktop();
    let device = std::sync::Arc::new(CaptureDevice::new().expect("the device of the capture"));
    let frame = RECT {
        left: 100,
        top: 100,
        right: 400,
        bottom: 300,
    };
    let mut shown = Vec::new();
    for (extended, what) in [
        (WINDOW_EX_STYLE(0), "with a redirection bitmap"),
        (WS_EX_NOREDIRECTIONBITMAP, "without a redirection bitmap"),
    ] {
        let window = shown_window(extended, frame);
        let centre = POINT {
            x: frame.left + 100 + WIDTH / 2,
            y: frame.top + 20 + HEIGHT / 2,
        };
        run_messages_for(Duration::from_millis(100));
        let before = captured_color(&device, window.0, centre);
        let child = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED,
                ::windows::core::w!("STATIC"),
                None,
                WS_CHILD | WS_VISIBLE | NOTIFY,
                100,
                20,
                WIDTH,
                HEIGHT,
                Some(window.0),
                None,
                None,
                None,
            )
        }
        .expect("the layered child window was not created; it needs the declaration of Windows 8 or later in the manifest");
        let mut section = Section::new(WIDTH, HEIGHT).expect("no pixels");
        // Opaque red in premultiplied B, G, R, A.
        section.pixels().fill(0xFFFF_0000);
        let size = SIZE {
            cx: WIDTH,
            cy: HEIGHT,
        };
        let origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                child,
                None,
                None,
                Some(&raw const size),
                Some(section.context),
                Some(&raw const origin),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        }
        .expect("the layered child window took no pixels");
        let mut color = captured_color(&device, window.0, centre);
        while !near(color, RED) {
            // timer after capture: the window announces no change of its pixels, so the test captures it again after the
            // messages of this pause; the wait has no bound of its own, and the runner of the tests ends a test beyond its limit
            run_messages_for(Duration::from_millis(100));
            color = captured_color(&device, window.0, centre);
        }
        shown.push(format!(
            "{what}: {before:?} before the child, {color:?} with it"
        ));
        assert!(
            !near(before, RED),
            "the window showed red before the child: {shown:?}"
        );
        assert!(
            near(color, RED),
            "the red of the layered child window does not show: {shown:?}"
        );
        // A BUTTON child window of the layered child window, as each window button holds for UI Automation, draws nothing over its
        // red, because a layered window that takes its pixels from UpdateLayeredWindow shows no child window.
        let _element = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                ::windows::core::w!("BUTTON"),
                ::windows::core::w!("Close"),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                WIDTH,
                HEIGHT,
                Some(child),
                None,
                None,
                None,
            )
        }
        .expect("the BUTTON window was not created");
        run_messages_for(Duration::from_millis(500));
        let with_element = captured_color(&device, window.0, centre);
        assert!(
            near(with_element, RED),
            "{what}: a BUTTON child window of the layered child window shows {with_element:?} over its red"
        );
    }
}

// A window without a redirection bitmap, as GPUI creates its windows, gets its window buttons as every other window does: the measurement
// above shows the pixels of a layered child window over such a window.
// contract: platform.windows.titlebar.buttons-fill-the-title-bar
#[test]
fn a_window_without_a_redirection_bitmap_gets_its_window_buttons() {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        CW_USEDEFAULT, CreateWindowExW, WS_EX_NOREDIRECTIONBITMAP,
    };
    let _desktop = hold_desktop();
    let window = TestWindow(
        unsafe {
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                ::windows::core::w!("STATIC"),
                ::windows::core::w!("soksak test window"),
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
        .expect("the test window was not created"),
    );
    assert_eq!(set_titlebar_height(window.handle(), 40.0), Ok(()));
    let buttons = window_buttons_of(window.0);
    let extended = unsafe { GetWindowLongPtrW(buttons, GWL_EXSTYLE) } as u32;
    assert_ne!(
        extended & WS_EX_LAYERED.0,
        0,
        "the window buttons have the extended style {extended:#x}, want a layered window"
    );
}

/// The system commands that window received, which the subclass records and answers as handled.
fn recorded_commands(window: HWND) -> std::rc::Rc<std::cell::RefCell<Vec<u32>>> {
    use ::windows::Win32::UI::Shell::SetWindowSubclass;
    thread_local! {
        static COMMANDS: std::rc::Rc<std::cell::RefCell<Vec<u32>>> = std::rc::Rc::default();
    }
    unsafe extern "system" fn record(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if message == WM_SYSCOMMAND {
            COMMANDS.with(|commands| commands.borrow_mut().push((wparam.0 & 0xFFF0) as u32));
            return LRESULT(0);
        }
        unsafe { ::windows::Win32::UI::Shell::DefSubclassProc(window, message, wparam, lparam) }
    }
    assert!(
        unsafe { SetWindowSubclass(window, Some(record), 0x7465_7374, 0) }.as_bool(),
        "the commands of the test window are not recorded"
    );
    COMMANDS.with(|commands| {
        commands.borrow_mut().clear();
        commands.clone()
    })
}

// Each window button is a button element of UI Automation with the name of its command and the Invoke pattern, which sends the window
// the command of the button, as the caption buttons of the system are; the BUTTON window of each passes the pointer to the window of the
// buttons, and a window that takes neither minimize nor maximize shows close alone (docs/spec/hosts.md#window-buttons).
// contract: platform.windows.titlebar.buttons-are-elements
#[test]
fn the_window_buttons_are_button_elements_that_run_their_commands() {
    use super::super::surface::tests::run_messages_for;
    use ::windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use ::windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationInvokePattern, UIA_ButtonControlTypeId,
        UIA_InvokePatternId,
    };
    use std::time::Duration;

    let _desktop = hold_desktop();
    // default: a thread that started COM in another model keeps it, and UI Automation works in either.
    let _started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .expect("UI Automation was not created");
    let window = TestWindow::new();
    let commands = recorded_commands(window.0);
    assert_eq!(set_titlebar_height(window.handle(), 40.0), Ok(()));
    let buttons = window_buttons_of(window.0);
    let elements = children_from_top(buttons);
    assert_eq!(
        elements.len(),
        3,
        "the window buttons have {} BUTTON windows",
        elements.len()
    );
    let frame = window_frame(buttons).expect("no frame of the buttons");
    let each = (frame.right - frame.left) / 3;
    let mut sorted = elements.clone();
    sorted.sort_by_key(|element| window_frame(*element).expect("no frame of an element").left);
    for (index, ((element, name), command)) in sorted
        .iter()
        .zip(["Minimize", "Maximize", "Close"])
        .zip([SC_MINIMIZE, SC_MAXIMIZE, SC_CLOSE])
        .enumerate()
    {
        let place = window_frame(*element).expect("no frame of an element");
        assert_eq!(
            (place.left, place.top, place.right, place.bottom),
            (
                frame.left + index as i32 * each,
                frame.top,
                frame.left + (index as i32 + 1) * each,
                frame.bottom
            ),
            "the place of the element {name}"
        );
        let hit = unsafe {
            SendMessageW(
                *element,
                WM_NCHITTEST,
                None,
                Some(screen_pixel(place.left + 1, place.top + 1)),
            )
        };
        assert_eq!(
            hit.0, HTTRANSPARENT as isize,
            "the hit test of the element {name}"
        );
        let item =
            unsafe { automation.ElementFromHandle(*element) }.expect("no element of the button");
        assert_eq!(
            unsafe { item.CurrentControlType() }.expect("no control type"),
            UIA_ButtonControlTypeId
        );
        assert_eq!(
            unsafe { item.CurrentName() }.expect("no name").to_string(),
            name
        );
        let invoke: IUIAutomationInvokePattern =
            unsafe { item.GetCurrentPatternAs(UIA_InvokePatternId) }.expect("no Invoke pattern");
        unsafe { invoke.Invoke() }.expect("the Invoke of the button failed");
        run_messages_for(Duration::from_millis(200));
        assert_eq!(
            commands.borrow().last(),
            Some(&command),
            "the command of {name}: {:?}",
            commands.borrow()
        );
    }
    let without_boxes = WS_OVERLAPPEDWINDOW.0 & !(WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
    unsafe { SetWindowLongPtrW(window.0, GWL_STYLE, without_boxes as isize) };
    assert_eq!(set_titlebar_height(window.handle(), 40.0), Ok(()));
    let elements = children_from_top(buttons);
    assert_eq!(
        elements.len(),
        1,
        "a window without minimize and maximize has {} elements",
        elements.len()
    );
    let item = unsafe { automation.ElementFromHandle(elements[0]) }.expect("no element of close");
    assert_eq!(
        unsafe { item.CurrentName() }.expect("no name").to_string(),
        "Close"
    );
}
