use super::*;

use std::time::{Duration, Instant};

use ::windows::Win32::Graphics::Gdi::{
    COMPLEXREGION, GDI_REGION_TYPE, GetRgnBox, GetWindowRgn, NULLREGION, SIMPLEREGION,
};
use ::windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetClassNameW, GetParent, MSG, MsgWaitForMultipleObjects, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, SW_SHOWNOACTIVATE, TranslateMessage, WINDOW_STYLE,
};
use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;

use crate::framework::PlatformWebview;
use crate::platform::windows::webview::tests::TestWebview;
use crate::platform::windows::webview::{set_main, set_main_appearance};
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

/// A shown test window with a registered main web view at the bounds left, top, right, bottom of the window.
pub(super) fn main_window(bounds: RECT) -> (TestWindow, TestWebview) {
    let window = TestWindow::new();
    let _was_shown = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
    let main = TestWebview::new(&window);
    unsafe { main.0.SetBounds(bounds) }.expect("the web view was not placed");
    set_main(window.handle(), main.id()).expect("the main web view was not registered");
    (window, main)
}

pub(super) fn whole() -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: 600,
        bottom: 400,
    }
}

/// A surface host of window, which the test closes when it still exists.
pub(in crate::platform::windows) struct TestSurface(pub(in crate::platform::windows) Handle);

impl TestSurface {
    pub(in crate::platform::windows) fn new(window: &TestWindow) -> Self {
        Self(create_surface(window.handle()).expect("the surface host was not created"))
    }

    pub(in crate::platform::windows) fn window(&self) -> HWND {
        hwnd(self.0)
    }
}

impl Drop for TestSurface {
    fn drop(&mut self) {
        if unsafe { IsWindow(Some(self.window())) }.as_bool() {
            unsafe { DestroyWindow(self.window()) }
                .expect("the test surface host was not destroyed");
        }
    }
}

/// A child window of parent with style at the frame x, y, width, height, in pixels.
fn child(parent: HWND, style: WINDOW_STYLE, x: i32, y: i32, width: i32, height: i32) -> HWND {
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            None,
            style,
            x,
            y,
            width,
            height,
            Some(parent),
            None,
            None,
            None,
        )
    }
    .expect("the child window was not created")
}

/// Whether window has the style WS_VISIBLE, which it keeps while its parent is hidden.
pub(super) fn is_shown(window: HWND) -> bool {
    (unsafe { GetWindowLongPtrW(window, GWL_STYLE) }) as u32 & WS_VISIBLE.0 != 0
}

/// The kind of the window region of window and its bounding box in the pixels of the window.
fn region_of(window: HWND) -> (GDI_REGION_TYPE, RECT) {
    let region = Region::new(0, 0, 0, 0).expect("a region was not created");
    let kind = unsafe { GetWindowRgn(window, region.0) };
    let mut bounds = RECT::default();
    let _kind = unsafe { GetRgnBox(region.0, &mut bounds) };
    (kind, bounds)
}

pub(super) fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

/// Fails the test when the window region of host is not of kind with the bounding box want.
pub(super) fn require_region(host: HWND, step: &str, kind: GDI_REGION_TYPE, want: RECT) {
    let (got, bounds) = region_of(host);
    assert!(
        got == kind && (kind == NULLREGION || bounds == want),
        "{step}: the region of the host is of kind {} with the box {bounds:?}, want the kind {} with the box {want:?}",
        got.0,
        kind.0
    );
}

/// The class name of window.
fn class_of(window: HWND) -> String {
    let mut name = [0u16; 256];
    let length = unsafe { GetClassNameW(window, &mut name) } as usize;
    String::from_utf16_lossy(&name[..length])
}

/// The child windows of parent from the top of their order without the shadow hosts.
fn hosts_from_top(parent: HWND) -> Vec<HWND> {
    children_from_top(parent)
        .into_iter()
        .filter(|child| class_of(*child) != "soksak-surface-shadow")
        .collect()
}

/// The child windows of parent from the top of their order.
fn children_from_top(parent: HWND) -> Vec<HWND> {
    let mut children = Vec::new();
    let mut child = unsafe { GetWindow(parent, GW_CHILD) }.ok();
    while let Some(current) = child {
        children.push(current);
        child = unsafe { GetWindow(current, GW_HWNDNEXT) }.ok();
    }
    children
}

/// Runs the messages of the test thread for duration, in which a change of the web view that its browser process makes arrives.
pub(in crate::platform::windows) fn run_messages_for(duration: Duration) {
    let start = Instant::now();
    while start.elapsed() < duration {
        let rest = duration.saturating_sub(start.elapsed()).as_millis() as u32;
        unsafe { MsgWaitForMultipleObjects(None, false, rest, QS_ALLINPUT) };
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            let _translated = unsafe { TranslateMessage(&message) };
            unsafe { DispatchMessageW(&message) };
        }
    }
}

/// The time in which a raise of a window of the web view that the browser process makes arrives in the test thread.
const SETTLE: Duration = Duration::from_millis(500);

// contract: platform.windows.surface-host.hidden-child-of-the-holder
#[test]
fn a_surface_host_is_a_hidden_child_of_the_window_of_its_main_web_view() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    assert_eq!(
        unsafe { GetParent(surface.window()) }.ok(),
        Some(window.0),
        "the surface host is no child of the window of the main web view"
    );
    let mut name = [0u16; 256];
    let length = unsafe { GetClassNameW(surface.window(), &mut name) } as usize;
    assert_eq!(
        String::from_utf16_lossy(&name[..length]),
        "soksak-surface-host"
    );
    assert!(!is_shown(surface.window()), "a new surface host shows");
    require_region(surface.window(), "a new host", NULLREGION, RECT::default());
}

// contract: platform.windows.surface-host.hidden-child-of-the-holder
#[test]
fn a_window_without_a_main_web_view_or_a_native_view_has_no_surface_host() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let refused = create_surface(window.handle())
        .expect_err("a window without a main web view or a native view has a surface host");
    assert!(
        refused.contains("has no main web view and no native view"),
        "the creation answered {refused}"
    );
}

/// The native view of window, which the test requires.
fn view_of_window(window: &TestWindow) -> HWND {
    hwnd(super::webview::native_view(window.handle()).expect("the window has no native view"))
}

// contract: platform.windows.surface-host.hidden-child-of-the-holder
#[test]
fn a_surface_host_of_a_window_without_a_main_web_view_is_in_its_native_view() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let view = view_of_window(&window);
    let surface = TestSurface::new(&window);
    assert_eq!(
        unsafe { GetParent(surface.window()) }.ok(),
        Some(view),
        "the surface host is no child of the native view"
    );
    assert_eq!(
        window_of_surface(surface.0, "the test").expect("the host has no window"),
        window.handle(),
        "the window of a host in the native view is not the top-level window"
    );
}

// contract: platform.windows.surface-host.frame-in-pixels-of-the-window
#[test]
fn the_frame_of_a_surface_host_in_a_native_view_counts_from_the_view() {
    use ::windows::Win32::Graphics::Gdi::MapWindowPoints;
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let view = view_of_window(&window);
    let surface = TestSurface::new(&window);
    place_surface(surface.0, 5.0, 6.0, 50.0, 40.0).expect("the host was not placed");
    let scale = scale_of(view).expect("the view has no scale");
    let mut frame = window_rect(surface.window()).expect("the host has no frame");
    let mut corners = [
        POINT {
            x: frame.left,
            y: frame.top,
        },
        POINT {
            x: frame.right,
            y: frame.bottom,
        },
    ];
    let _mapped = unsafe { MapWindowPoints(None, Some(view), &mut corners) };
    frame = rect(corners[0].x, corners[0].y, corners[1].x, corners[1].y);
    assert_eq!(
        frame,
        rect(
            (5.0 * scale).round() as i32,
            (6.0 * scale).round() as i32,
            (55.0 * scale).round() as i32,
            (46.0 * scale).round() as i32
        ),
        "the host does not lie at its frame in the client area of the native view"
    );
}

// contract: platform.windows.native-view.region-is-its-shown-children
#[test]
fn the_region_of_a_native_view_is_its_shown_child_windows() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let view = view_of_window(&window);
    require_region(view, "a new native view", NULLREGION, RECT::default());
    let content = child(view, WS_CHILD | WS_VISIBLE, 10, 20, 100, 50);
    require_region(view, "a shown child", SIMPLEREGION, rect(10, 20, 110, 70));
    let _was_shown = unsafe { ShowWindow(content, SW_HIDE) };
    require_region(view, "a hidden child", NULLREGION, RECT::default());
    let _was_shown = unsafe { ShowWindow(content, SW_SHOWNA) };
    require_region(
        view,
        "a child shown again",
        SIMPLEREGION,
        rect(10, 20, 110, 70),
    );
    unsafe { SetWindowPos(content, None, 30, 40, 60, 20, SWP_NOZORDER | SWP_NOACTIVATE) }
        .expect("the child was not placed");
    require_region(view, "a moved child", SIMPLEREGION, rect(30, 40, 90, 60));
    let cut = Region::new(0, 0, 20, 10).expect("a region was not created");
    cut.give(content)
        .expect("the region of the child was not set");
    require_region(
        view,
        "a child with a region",
        SIMPLEREGION,
        rect(30, 40, 50, 50),
    );
    let second = child(view, WS_CHILD | WS_VISIBLE, 200, 100, 10, 10);
    require_region(
        view,
        "two shown children",
        COMPLEXREGION,
        rect(30, 40, 210, 110),
    );
    unsafe { DestroyWindow(second) }.expect("the second child was not destroyed");
    unsafe { DestroyWindow(content) }.expect("the child was not destroyed");
    require_region(view, "no child", NULLREGION, RECT::default());
}

// contract: platform.windows.native-view.region-is-its-shown-children
#[test]
fn the_region_of_a_native_view_follows_the_region_of_its_surface_hosts() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let view = view_of_window(&window);
    let surface = TestSurface::new(&window);
    place_surface(surface.0, 0.0, 0.0, 300.0, 200.0).expect("the host was not placed");
    set_surface_hidden_handle(surface.0, false).expect("the host was not shown");
    require_region(view, "a host without content", NULLREGION, RECT::default());
    let _content = child(surface.window(), WS_CHILD | WS_VISIBLE, 10, 10, 40, 30);
    let host = window_rect(surface.window()).expect("the host has no frame");
    let origin = window_rect(view).expect("the view has no frame");
    let (x, y) = (host.left - origin.left, host.top - origin.top);
    require_region(
        view,
        "a host with content",
        SIMPLEREGION,
        rect(x + 10, y + 10, x + 50, y + 40),
    );
}

// contract: surface-host.hosts-stand-in-the-order-of-their-layers
#[test]
fn the_surface_hosts_stand_in_the_order_of_their_layers() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let below = children_from_top(window.0);
    let first = TestSurface::new(&window);
    let order = children_from_top(window.0);
    assert_eq!(
        order[0],
        first.window(),
        "the host is not above the windows of the main web view"
    );
    assert_eq!(
        &order[1..],
        &below[..],
        "the host changed the order of the windows of the main web view"
    );
    let take = |surface: &TestSurface, layer: u8| {
        set_surface_layer(surface.0, layer)
            .unwrap_or_else(|error| panic!("the layer {layer} failed: {error}"));
    };
    let layered = |layer: u8| {
        let surface = TestSurface::new(&window);
        take(&surface, layer);
        surface
    };
    let expect = |what: &str, want: &[&TestSurface]| {
        let want: Vec<HWND> = want.iter().map(|surface| surface.window()).collect();
        assert_eq!(&hosts_from_top(window.0)[..want.len()], &want[..], "{what}");
    };
    take(&first, 10);
    let dialog = layered(30);
    let sidebar = layered(10);
    let layer = layered(20);
    expect(
        "the hosts do not stand by their layers",
        &[&dialog, &layer, &sidebar, &first],
    );
    take(&first, 20);
    expect(
        "a host that takes a higher layer does not stand at the top of that layer",
        &[&dialog, &first, &layer, &sidebar],
    );
    take(&layer, 20);
    expect(
        "the layer that a host holds moved it",
        &[&dialog, &first, &layer, &sidebar],
    );
    take(&dialog, 10);
    expect(
        "a host that takes a lower layer does not stand at the top of that layer",
        &[&first, &layer, &dialog, &sidebar],
    );
}

// contract: surface-host.a-raise-puts-a-host-at-the-top-of-its-layer
#[test]
fn a_raise_puts_a_surface_host_at_the_top_of_its_layer() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let layered = |layer: u8| {
        let surface = TestSurface::new(&window);
        set_surface_layer(surface.0, layer)
            .unwrap_or_else(|error| panic!("the layer {layer} failed: {error}"));
        surface
    };
    let card = layered(10);
    let first = layered(20);
    let second = layered(20);
    let dialog = layered(30);
    raise_surface(first.0).expect("the raise failed");
    let want = [
        dialog.window(),
        first.window(),
        second.window(),
        card.window(),
    ];
    assert_eq!(
        &hosts_from_top(window.0)[..want.len()],
        &want[..],
        "the raised host does not stand at the top of its layer"
    );
    unsafe { DestroyWindow(card.window()) }.expect("the host was not destroyed");
    raise_surface(card.0).expect_err("the raise of a closed host succeeded");
}

// contract: surface-host.a-layer-host-has-rounded-corners-and-a-shadow-host
#[test]
fn a_layer_host_has_rounded_corners_and_a_shadow_host_below_it() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    set_surface_layer(surface.0, 20).expect("the layer 20 failed");
    let shadow_of = |host: HWND| {
        let children = children_from_top(window.0);
        let at = children
            .iter()
            .position(|child| *child == host)
            .expect("the host is no child of its window");
        let shadow = children
            .get(at + 1)
            .copied()
            .expect("no window stands below the host");
        assert_eq!(
            class_of(shadow),
            "soksak-surface-shadow",
            "the window below the host is no shadow host"
        );
        shadow
    };
    let shadow = shadow_of(surface.window());
    let style = (unsafe { GetWindowLongPtrW(shadow, GWL_EXSTYLE) }) as u32;
    assert_eq!(
        style & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0),
        WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0,
        "the shadow host is no layered window that takes no input"
    );
    place_surface(surface.0, 100.0, 80.0, 200.0, 120.0).expect("the host was not placed");
    let scale = f64::from(unsafe { GetDpiForWindow(window.0) }) / 96.0;
    let pixels = |points: f64| (points * scale).round() as i32;
    let frame = window_rect(surface.window()).expect("the frame of the host");
    let want = rect(
        frame.left - pixels(40.0),
        frame.top - pixels(26.0),
        frame.right + pixels(40.0),
        frame.bottom + pixels(54.0),
    );
    assert_eq!(
        window_rect(shadow).expect("the frame of the shadow host"),
        want,
        "the shadow host is not the frame of its host widened by 40, 26 and 54 points"
    );
    let _content = child(
        surface.window(),
        WS_CHILD | WS_VISIBLE,
        0,
        0,
        frame.right - frame.left,
        frame.bottom - frame.top,
    );
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    assert!(
        is_shown(shadow),
        "the shadow host does not show with its host"
    );
    assert_eq!(
        region_of(surface.window()).0,
        COMPLEXREGION,
        "the region of the host of layer 20 is no rounded rectangle"
    );
    set_surface_hidden_handle(surface.0, true).expect("the host did not hide");
    assert!(
        !is_shown(shadow),
        "the shadow host shows while its host is hidden"
    );
    set_surface_layer(surface.0, 10).expect("the layer 10 failed");
    assert!(
        !unsafe { IsWindow(Some(shadow)) }.as_bool(),
        "a host that left layer 20 kept its shadow host"
    );
    set_surface_layer(surface.0, 20).expect("the layer 20 failed");
    let shadow = shadow_of(surface.window());
    unsafe { DestroyWindow(surface.window()) }.expect("the host was not destroyed");
    assert!(
        !unsafe { IsWindow(Some(shadow)) }.as_bool(),
        "the close of a layer host kept its shadow host"
    );
}

// A surface host and the dialog host of a window with window buttons stand below the buttons, and a child window that the framework
// creates after the buttons, as the window of a WebView2 that it creates again, leaves them on top.
// contract: platform.windows.titlebar.top-windows-stay-below-the-buttons
#[test]
fn the_top_windows_of_a_window_stay_below_its_window_buttons() {
    use ::windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    super::super::titlebar::set_titlebar_height(window.handle(), 40.0)
        .expect("the title bar was not set");
    // default: FindWindowExW fails when the window has no child window of the class, which the test reports.
    let buttons = unsafe {
        FindWindowExW(
            Some(window.0),
            None,
            super::super::window_buttons::CLASS,
            None,
        )
    }
    .expect("the window has no window of the class of the window buttons");
    assert_eq!(
        children_from_top(window.0)[0],
        buttons,
        "the buttons are not above the windows of the main web view"
    );
    let first = TestSurface::new(&window);
    assert_eq!(
        &children_from_top(window.0)[..2],
        &[buttons, first.window()],
        "the host is not directly below the buttons"
    );
    set_surface_layer(first.0, 30).expect("the layer 30 failed");
    let second = TestSurface::new(&window);
    set_surface_layer(second.0, 10).expect("the layer 10 failed");
    assert_eq!(
        &children_from_top(window.0)[..3],
        &[buttons, first.window(), second.window()],
        "the dialog host is not directly below the buttons with the later host below it"
    );
    let later = TestWindow::child_of(&window);
    // The system places a new child window at the bottom of its siblings, so the buttons stay on top and the later child window is last.
    let order = children_from_top(window.0);
    assert_eq!(
        (order.first(), order.last()),
        (Some(&buttons), Some(&later.0)),
        "the buttons are not on top with the later child window last"
    );
}

// The main web view of a framework changes its bounds at each size of its window, follows the appearance of the application and takes
// the keyboard; WebView2 moves no window of its own over the surface hosts at any of them.
// contract: platform.windows.surface-host.stays-above-the-main-web-view
#[test]
fn the_surface_hosts_stay_above_the_main_web_view_when_it_changes() {
    let _desktop = hold_desktop();
    let (window, main) = main_window(whole());
    let surface = TestSurface::new(&window);
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    let require_top = |step: &str| {
        run_messages_for(SETTLE);
        assert_eq!(
            children_from_top(window.0).first(),
            Some(&surface.window()),
            "after {step} the host is not above the windows of the main web view"
        );
    };
    unsafe { main.0.SetBounds(rect(0, 0, 500, 300)) }.expect("the web view was not resized");
    require_top("a resize");
    let view = PlatformWebview {
        webview: std::ptr::null_mut(),
        controller: main.id() as *mut std::ffi::c_void,
        window: std::ptr::null_mut(),
    };
    set_main_appearance(&view, true).expect("the dark appearance was not set");
    require_top("the dark appearance");
    set_main_appearance(&view, false).expect("the light appearance was not set");
    require_top("the light appearance");
    unsafe {
        main.0
            .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
    }
    .expect("the web view did not take the keyboard");
    require_top("the focus of the main web view");
}

// contract: platform.windows.surface-host.frame-in-pixels-of-the-window
#[test]
fn the_frame_of_a_surface_host_is_rounded_to_the_pixels_of_its_window() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(rect(30, 40, 630, 440));
    let surface = TestSurface::new(&window);
    let scale = f64::from(unsafe { GetDpiForWindow(window.0) }) / 96.0;
    place_surface(surface.0, 10.3, 20.6, 100.2, 50.5).expect("the host was not placed");
    let want = [
        (10.3 * scale).round() as i32,
        (20.6 * scale).round() as i32,
        (110.5 * scale).round() as i32,
        (71.1 * scale).round() as i32,
    ];
    let mut origin = POINT::default();
    assert!(unsafe { ClientToScreen(window.0, &mut origin) }.as_bool());
    let frame = window_rect(surface.window()).expect("the frame of the host");
    assert_eq!(
        [
            frame.left - origin.x,
            frame.top - origin.y,
            frame.right - origin.x,
            frame.bottom - origin.y
        ],
        [want[0] + 30, want[1] + 40, want[2] + 30, want[3] + 40],
        "the host does not lie at the frame in the page of the main web view"
    );
    assert_eq!(
        surface_frame(surface.0),
        Ok([
            f64::from(want[0]) / scale,
            f64::from(want[1]) / scale,
            f64::from(want[2] - want[0]) / scale,
            f64::from(want[3] - want[1]) / scale,
        ])
    );
}

// contract: platform.windows.surface-host.shows-without-the-keyboard
#[test]
fn a_surface_host_shows_without_taking_the_keyboard_and_hides() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let focus = unsafe { GetFocus() };
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    assert!(
        is_shown(surface.window()),
        "the host does not show after its show"
    );
    assert_eq!(
        unsafe { GetFocus() },
        focus,
        "the show moved the keyboard focus"
    );
    set_surface_hidden_handle(surface.0, true).expect("the host did not hide");
    assert!(!is_shown(surface.window()), "the host shows after its hide");
}

// contract: platform.windows.surface-host.region-is-its-shown-content
#[test]
fn the_region_of_a_surface_host_is_its_shown_child_windows() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let host = surface.window();
    place_surface(surface.0, 0.0, 0.0, 400.0, 300.0).expect("the host was not placed");
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    let shown = child(host, WS_CHILD | WS_VISIBLE, 10, 10, 50, 20);
    require_region(host, "a shown child", SIMPLEREGION, rect(10, 10, 60, 30));
    unsafe {
        SetWindowPos(
            shown,
            None,
            30,
            40,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .expect("the child was not moved");
    require_region(host, "a moved child", SIMPLEREGION, rect(30, 40, 80, 60));
    unsafe {
        SetWindowPos(
            shown,
            None,
            0,
            0,
            70,
            25,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .expect("the child was not sized");
    require_region(host, "a sized child", SIMPLEREGION, rect(30, 40, 100, 65));
    let _was_shown = unsafe { ShowWindow(shown, SW_HIDE) };
    require_region(host, "a hidden child", NULLREGION, RECT::default());
    let _was_shown = unsafe { ShowWindow(shown, SW_SHOWNA) };
    require_region(
        host,
        "a child shown again",
        SIMPLEREGION,
        rect(30, 40, 100, 65),
    );
    let hidden = child(host, WS_CHILD, 200, 100, 40, 40);
    require_region(
        host,
        "a hidden second child",
        SIMPLEREGION,
        rect(30, 40, 100, 65),
    );
    let _was_shown = unsafe { ShowWindow(hidden, SW_SHOWNA) };
    require_region(
        host,
        "two shown children",
        COMPLEXREGION,
        rect(30, 40, 240, 140),
    );
    unsafe { DestroyWindow(hidden) }.expect("the second child was not destroyed");
    require_region(
        host,
        "a destroyed child",
        SIMPLEREGION,
        rect(30, 40, 100, 65),
    );
    unsafe { DestroyWindow(shown) }.expect("the child was not destroyed");
    require_region(host, "no child", NULLREGION, RECT::default());
    // A show of a child window of a hidden host sends no WM_WINDOWPOSCHANGED, so the show of the host reads the child.
    set_surface_hidden_handle(surface.0, true).expect("the host did not hide");
    let _late = child(host, WS_CHILD | WS_VISIBLE, 5, 5, 20, 20);
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    require_region(
        host,
        "a child shown while the host was hidden",
        SIMPLEREGION,
        rect(5, 5, 25, 25),
    );
}

// contract: platform.windows.surface-host.closed-host-is-refused
#[test]
fn a_closed_surface_host_is_refused() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    close_surface(surface.0).expect("the host was not closed");
    assert!(
        !unsafe { IsWindow(Some(surface.window())) }.as_bool(),
        "the closed host is a window"
    );
    let refused =
        set_surface_layer(surface.0, 30).expect_err("the layer of a closed host succeeded");
    assert!(
        refused.contains("is no surface host"),
        "the layer answered {refused}"
    );
    // A host that the system destroyed, as with its window, is forgotten as well.
    let other = TestSurface::new(&window);
    unsafe { DestroyWindow(other.window()) }.expect("the host was not destroyed");
    assert!(
        surface_frame(other.0).is_err(),
        "a destroyed host is still a surface host"
    );
}

// contract: platform.windows.surface-host.region-leaves-out-the-dom-overlays
#[test]
fn the_region_of_a_surface_host_leaves_out_its_visible_dom_overlays() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let host = surface.window();
    let scale = f64::from(unsafe { GetDpiForWindow(window.0) }) / 96.0;
    let overlay = |left: f64, top: f64, right: f64, bottom: f64, visible: bool| DOMOverlay {
        insets: crate::platform::Insets {
            left: left / scale,
            top: top / scale,
            right: right / scale,
            bottom: bottom / scale,
        },
        visible,
    };
    place_surface(surface.0, 0.0, 0.0, 400.0 / scale, 300.0 / scale)
        .expect("the host was not placed");
    let _content = child(host, WS_CHILD | WS_VISIBLE, 0, 0, 400, 300);
    require_region(host, "no overlay", SIMPLEREGION, rect(0, 0, 400, 300));
    set_surface_overlays(surface.0, &[overlay(200.0, 0.0, 0.0, 0.0, true)])
        .expect("the overlays were not set");
    require_region(
        host,
        "an overlay over the right half",
        SIMPLEREGION,
        rect(0, 0, 200, 300),
    );
    let hidden = overlay(200.0, 0.0, 0.0, 0.0, false);
    set_surface_overlays(surface.0, &[hidden]).expect("the overlays were not set");
    require_region(host, "a hidden overlay", SIMPLEREGION, rect(0, 0, 400, 300));
    set_surface_overlays(
        surface.0,
        &[hidden, overlay(100.0, 100.0, 100.0, 100.0, true)],
    )
    .expect("the overlays were not set");
    require_region(
        host,
        "an overlay in the middle",
        COMPLEXREGION,
        rect(0, 0, 400, 300),
    );
    set_surface_overlays(surface.0, &[overlay(0.0, 0.0, 200.0, 0.0, true)])
        .expect("the overlays were not set");
    require_region(
        host,
        "an overlay over the left half",
        SIMPLEREGION,
        rect(200, 0, 400, 300),
    );
    // The right inset counts from the right edge of the frame, so the overlay narrows with the host.
    place_surface(surface.0, 0.0, 0.0, 300.0 / scale, 300.0 / scale)
        .expect("the host was not placed");
    require_region(
        host,
        "the overlay of a narrower host",
        SIMPLEREGION,
        rect(100, 0, 400, 300),
    );
    let mut infinite = overlay(0.0, 0.0, 0.0, 0.0, true);
    infinite.insets.left = f64::NAN;
    let refused = set_surface_overlays(surface.0, &[infinite])
        .expect_err("the overlay without finite insets was accepted");
    assert!(refused.contains("has no finite insets"), "{refused}");
    require_region(
        host,
        "a refused overlay",
        SIMPLEREGION,
        rect(100, 0, 400, 300),
    );
    set_surface_overlays(surface.0, &[]).expect("the overlays were not set");
    require_region(host, "no overlay again", SIMPLEREGION, rect(0, 0, 400, 300));
}

// contract: platform.windows.surface-host.region-leaves-out-the-window-overlays
#[test]
fn the_region_of_a_surface_host_leaves_out_the_window_overlays_of_its_window() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let host = surface.window();
    let scale = f64::from(unsafe { GetDpiForWindow(window.0) }) / 96.0;
    // A rectangle of the page, given in pixels, as a window overlay.
    let overlay = |x: f64, y: f64, w: f64, h: f64, visible: bool, cut: bool| WindowOverlay {
        x: x / scale,
        y: y / scale,
        w: w / scale,
        h: h / scale,
        visible,
        cut,
    };
    // The host lies at 100, 50 of the page, so the overlays count from that origin in the host.
    place_surface(
        surface.0,
        100.0 / scale,
        50.0 / scale,
        400.0 / scale,
        300.0 / scale,
    )
    .expect("the host was not placed");
    let _content = child(host, WS_CHILD | WS_VISIBLE, 0, 0, 400, 300);
    require_region(host, "no overlay", SIMPLEREGION, rect(0, 0, 400, 300));
    set_window_overlays(
        window.handle(),
        &[overlay(300.0, 50.0, 200.0, 300.0, true, true)],
    )
    .expect("the window overlays were not set");
    require_region(
        host,
        "an overlay over the right half of the host",
        SIMPLEREGION,
        rect(0, 0, 200, 300),
    );
    // A region decides the drawing and the pointer together, so an overlay without cut is left out as well.
    set_window_overlays(
        window.handle(),
        &[overlay(100.0, 50.0, 200.0, 300.0, true, false)],
    )
    .expect("the window overlays were not set");
    require_region(
        host,
        "an overlay without cut over the left half of the host",
        SIMPLEREGION,
        rect(200, 0, 400, 300),
    );
    set_window_overlays(
        window.handle(),
        &[overlay(100.0, 50.0, 200.0, 300.0, false, true)],
    )
    .expect("the window overlays were not set");
    require_region(host, "a hidden overlay", SIMPLEREGION, rect(0, 0, 400, 300));
    // An overlay outside the host leaves nothing out of it.
    set_window_overlays(
        window.handle(),
        &[overlay(0.0, 0.0, 100.0, 50.0, true, true)],
    )
    .expect("the window overlays were not set");
    require_region(
        host,
        "an overlay beside the host",
        SIMPLEREGION,
        rect(0, 0, 400, 300),
    );
    // A host created after the overlays leaves them out as well.
    set_window_overlays(
        window.handle(),
        &[overlay(0.0, 0.0, 600.0, 150.0, true, true)],
    )
    .expect("the window overlays were not set");
    require_region(
        host,
        "an overlay over the top of the host",
        SIMPLEREGION,
        rect(0, 100, 400, 300),
    );
    let later = TestSurface::new(&window);
    place_surface(later.0, 0.0, 0.0, 200.0 / scale, 200.0 / scale)
        .expect("the later host was not placed");
    let _later_content = child(later.window(), WS_CHILD | WS_VISIBLE, 0, 0, 200, 200);
    require_region(
        later.window(),
        "the overlay of a later host",
        SIMPLEREGION,
        rect(0, 150, 200, 200),
    );
    let mut infinite = overlay(0.0, 0.0, 10.0, 10.0, true, true);
    infinite.x = f64::NAN;
    let refused = set_window_overlays(window.handle(), &[infinite])
        .expect_err("the overlay without a finite origin was accepted");
    assert!(refused.contains("is no rectangle"), "{refused}");
    require_region(
        host,
        "a refused overlay",
        SIMPLEREGION,
        rect(0, 100, 400, 300),
    );
    set_window_overlays(window.handle(), &[]).expect("the window overlays were not set");
    require_region(host, "no overlay again", SIMPLEREGION, rect(0, 0, 400, 300));
}

// contract: platform.windows.surface-host.region-leaves-out-the-window-overlays
#[test]
fn the_window_overlays_of_no_window_are_refused() {
    let _desktop = hold_desktop();
    assert_eq!(
        set_window_overlays(0, &[]),
        Err("cannot set window overlays without a window".to_string())
    );
    let window = TestWindow::new();
    let gone = window.handle();
    drop(window);
    assert_eq!(
        set_window_overlays(gone, &[]),
        Err(format!("window overlays: the window {gone:#x} is gone"))
    );
}

/// The color of the screen at the point x, y of the screen, as red, green and blue. While another desktop than the desktop of the test
/// thread takes the input, such as the desktop of a screen saver, the screen shows no window of the test, so the read fails at once
/// with the input desktop that it found instead of with the color of that desktop.
pub(in crate::platform::windows) fn screen_color(x: i32, y: i32) -> [u8; 3] {
    use ::windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    use ::windows::Win32::System::Threading::GetCurrentThreadId;

    use super::super::window::{input_desktop, other_input_desktop, thread_desktop};
    let own = thread_desktop(unsafe { GetCurrentThreadId() });
    match other_input_desktop(&own, &input_desktop()) {
        Ok(None) => {}
        Ok(Some(other)) => panic!("the screen shows no window of the test: {other}"),
        Err(failure) => panic!("the screen read: {failure}"),
    }
    let screen = unsafe { GetDC(None) };
    assert!(!screen.is_invalid(), "the screen has no device context");
    let color = unsafe { GetPixel(screen, x, y) }.0;
    let _released = unsafe { ReleaseDC(None, screen) };
    [color as u8, (color >> 8) as u8, (color >> 16) as u8]
}

/// Whether each channel of got lies within 8 of want.
pub(in crate::platform::windows) fn near(got: [u8; 3], want: [u8; 3]) -> bool {
    got.iter()
        .zip(want)
        .all(|(got, want)| got.abs_diff(want) <= 8)
}

/// Raises window above every window of the desktop without activating it and requires that the point at of the screen shows window,
/// so a color that a probe reads there is the color of the test window and not of a window in front of it.
pub(in crate::platform::windows) fn expose(window: HWND, at: POINT) {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, HWND_TOPMOST, WindowFromPoint,
    };
    unsafe {
        SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .expect("the test window was not raised");
    run_messages_for(SETTLE);
    let found = unsafe { WindowFromPoint(at) };
    assert_eq!(
        unsafe { GetAncestor(found, GA_ROOT) },
        window,
        "the point {at:?} of the screen shows the window {found:?}, not the test window"
    );
}

/// Shows html in web and waits until the screen shows the color want at the point at of the screen, or fails after 10 s with the
/// color that it shows.
fn show_page(web: &TestWebview, html: &str, at: POINT, want: [u8; 3], what: &str) {
    let view = unsafe { web.0.CoreWebView2() }.expect("the web view has no ICoreWebView2");
    let wide: Vec<u16> = html.encode_utf16().chain(Some(0)).collect();
    unsafe { view.NavigateToString(PCWSTR(wide.as_ptr())) }.expect("the page was not shown");
    let start = Instant::now();
    let mut color = screen_color(at.x, at.y);
    while !near(color, want) && start.elapsed() < Duration::from_secs(10) {
        run_messages_for(Duration::from_millis(100));
        color = screen_color(at.x, at.y);
    }
    assert!(
        near(color, want),
        "the screen shows {color:?} at {at:?}, want the {what} {want:?}"
    );
}

// The measurement that decides the opacity of a surface host (docs/spec/native-surfaces.md#surface-hosts-on-windows): a document
// WebView2 in a surface host with WS_EX_LAYERED and LWA_ALPHA of 128 over a blue main page shows its red page blended with the blue
// page below. A layered child window needs the Windows 8 declaration of the manifest of the test executable.
// contract: platform.windows.surface-host.opacity-is-a-layered-child
#[test]
fn a_document_web_view_in_a_layered_surface_host_follows_its_opacity() {
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW,
        WS_EX_LAYERED,
    };
    let _desktop = hold_desktop();
    let (window, main) = main_window(whole());
    let mut origin = POINT::default();
    assert!(
        unsafe { ClientToScreen(window.0, &mut origin) }.as_bool(),
        "the window has no place on the screen"
    );
    let beside = POINT {
        x: origin.x + 20,
        y: origin.y + 20,
    };
    expose(window.0, beside);
    show_page(
        &main,
        "<!doctype html><body style='margin:0;background:#0000ff'></body>",
        beside,
        [0, 0, 255],
        "blue main page",
    );
    let surface = TestSurface::new(&window);
    let scale = f64::from(unsafe { GetDpiForWindow(window.0) }) / 96.0;
    place_surface(
        surface.0,
        100.0 / scale,
        100.0 / scale,
        200.0 / scale,
        150.0 / scale,
    )
    .expect("the host was not placed");
    let host = surface.window();
    let style = unsafe { GetWindowLongPtrW(host, GWL_EXSTYLE) };
    let _previous_style =
        unsafe { SetWindowLongPtrW(host, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize) };
    unsafe { SetLayeredWindowAttributes(host, Default::default(), 128, LWA_ALPHA) }
        .expect("the host did not become a layered window");
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    let document = TestWebview::in_parent(host);
    unsafe { document.0.SetBounds(rect(0, 0, 200, 150)) }.expect("the document was not placed");
    unsafe { document.0.SetIsVisible(true) }.expect("the document did not show");
    let inside = POINT {
        x: origin.x + 200,
        y: origin.y + 175,
    };
    show_page(
        &document,
        "<!doctype html><body style='margin:0;background:#ff0000'></body>",
        inside,
        [128, 0, 127],
        "red document blended with the blue main page at the opacity 128 / 255",
    );
}

// The measurement that decides the paint of an image region (docs/spec/native-surfaces.md#image-regions-on-windows): a layered child
// window of the main window above its surface host, as a sibling of the host and of the web view container, that holds a red frame
// with the alpha 128 in premultiplied B, G, R, A, given with UpdateLayeredWindow, shows over a blue main page the red frame blended
// with the blue page below, and its window region cut to its left half shows the blue page in the right half. A layered child of the
// surface host itself blends with the white background of the host instead, since the host is opaque where its region shows.
// contract: platform.windows.image-region.view-beside-its-host
#[test]
fn a_layered_child_window_blends_its_pixels_with_the_main_web_view() {
    use ::windows::Win32::Foundation::{COLORREF, SIZE};
    use ::windows::Win32::Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, SelectObject,
    };
    use ::windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
    use ::windows::Win32::UI::WindowsAndMessaging::{
        ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED,
    };
    const WIDTH: i32 = 200;
    const HEIGHT: i32 = 150;
    let _desktop = hold_desktop();
    let (window, main) = main_window(whole());
    let mut origin = POINT::default();
    assert!(
        unsafe { ClientToScreen(window.0, &mut origin) }.as_bool(),
        "the window has no place on the screen"
    );
    let beside = POINT {
        x: origin.x + 20,
        y: origin.y + 20,
    };
    expose(window.0, beside);
    show_page(
        &main,
        "<!doctype html><body style='margin:0;background:#0000ff'></body>",
        beside,
        [0, 0, 255],
        "blue main page",
    );
    let surface = TestSurface::new(&window);
    let scale = f64::from(unsafe { GetDpiForWindow(window.0) }) / 96.0;
    place_surface(
        surface.0,
        100.0 / scale,
        100.0 / scale,
        f64::from(WIDTH) / scale,
        f64::from(HEIGHT) / scale,
    )
    .expect("the host was not placed");
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    let view = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
            w!("STATIC"),
            None,
            WS_CHILD | WS_VISIBLE,
            100,
            100,
            WIDTH,
            HEIGHT,
            Some(window.0),
            None,
            None,
            None,
        )
    }
    .expect("the layered child window was not created");
    unsafe {
        SetWindowPos(
            view,
            Some(::windows::Win32::UI::WindowsAndMessaging::HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .expect("the layered child window was not raised over the host");
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: WIDTH,
            biHeight: -HEIGHT,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let memory = unsafe { CreateCompatibleDC(None) };
    assert!(!memory.is_invalid(), "no memory device context");
    let mut bits = std::ptr::null_mut();
    let bitmap =
        unsafe { CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) }
            .expect("the DIB section was not created");
    // SAFETY: the DIB section holds WIDTH × HEIGHT pixels of 4 bytes.
    let pixels =
        unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), (WIDTH * HEIGHT * 4) as usize) };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        *pixel = [0, 0, 128, 128];
    }
    let previous = unsafe { SelectObject(memory, bitmap.into()) };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let size = SIZE {
        cx: WIDTH,
        cy: HEIGHT,
    };
    let source = POINT::default();
    let updated = unsafe {
        UpdateLayeredWindow(
            view,
            None,
            None,
            Some(&raw const size),
            Some(memory),
            Some(&raw const source),
            COLORREF(0),
            Some(&raw const blend),
            ULW_ALPHA,
        )
    };
    let _bitmap_back = unsafe { SelectObject(memory, previous) };
    let _deleted = unsafe { DeleteDC(memory) };
    let _freed = unsafe { DeleteObject(bitmap.into()) };
    updated.expect("the layered child window took no frame");
    let left = unsafe { CreateRectRgn(0, 0, WIDTH / 2, HEIGHT) };
    // SetWindowRgn owns the region once it succeeds, and a failure leaves the whole window, which the read of the right half reports.
    let _cut = unsafe { SetWindowRgn(view, Some(left), true) };
    let inside = (origin.x + 150, origin.y + 175);
    let start = Instant::now();
    let mut color = screen_color(inside.0, inside.1);
    while !near(color, [128, 0, 127]) && start.elapsed() < Duration::from_secs(5) {
        run_messages_for(Duration::from_millis(100));
        color = screen_color(inside.0, inside.1);
    }
    assert!(
        near(color, [128, 0, 127]),
        "the screen shows {color:?} inside the layered child window, want the red frame blended with the blue page [128, 0, 127]"
    );
    let cut = screen_color(origin.x + 250, origin.y + 175);
    assert!(
        near(cut, [0, 0, 255]),
        "the screen shows {cut:?} in the part that the window region of the layered child window cuts, want the blue page [0, 0, 255]"
    );
}

// contract: platform.windows.surface-host.opacity-is-a-layered-child
#[test]
fn the_opacity_of_a_surface_host_is_its_layered_alpha() {
    use ::windows::Win32::Foundation::COLORREF;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetLayeredWindowAttributes, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA,
        WS_EX_LAYERED,
    };
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let host = surface.window();
    for alpha in [-0.1, 1.1, f64::NAN] {
        let refused = set_surface_alpha_handle(surface.0, alpha)
            .expect_err("an opacity outside 0 to 1 was accepted");
        assert!(refused.contains("outside 0 to 1"), "{refused}");
    }
    set_surface_alpha_handle(surface.0, 0.5).expect("the host took no opacity");
    let style = unsafe { GetWindowLongPtrW(host, GWL_EXSTYLE) };
    let mut alpha = 0u8;
    let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS::default();
    unsafe {
        GetLayeredWindowAttributes(
            host,
            None::<*mut COLORREF>,
            Some(&raw mut alpha),
            Some(&raw mut flags),
        )
    }
    .expect("the layered attributes of the host were not read");
    assert!(
        style & WS_EX_LAYERED.0 as isize != 0 && alpha == 128 && flags.contains(LWA_ALPHA),
        "the host at the opacity 0.5 has the extended style {style:#x} and the alpha {alpha}, want a layered window with the alpha 128"
    );
    set_surface_alpha_handle(surface.0, 1.0).expect("the host took no opacity");
    assert_eq!(
        unsafe { GetWindowLongPtrW(host, GWL_EXSTYLE) } & WS_EX_LAYERED.0 as isize,
        0,
        "the host at the opacity 1 is a layered window"
    );
}

// contract: platform.windows.window.facts-list-the-surface-hosts
#[test]
fn the_facts_of_a_window_list_its_surface_hosts_from_the_bottom() {
    use ::windows::Win32::Graphics::Gdi::MapWindowPoints;
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    let _view = view_of_window(&window);
    let lower = TestSurface::new(&window);
    let upper = TestSurface::new(&window);
    place_surface(lower.0, 5.0, 6.0, 50.0, 40.0).expect("the lower host was not placed");
    place_surface(upper.0, 10.0, 20.0, 30.0, 30.0).expect("the upper host was not placed");
    set_surface_hidden_handle(upper.0, false).expect("the upper host was not shown");
    let read =
        super::window::window_facts_begin(window.handle()).expect("the facts were not begun");
    let facts = super::window::window_facts_finish(read).expect("the facts were not finished");
    let surfaces = facts["nativeSurfaces"]
        .as_array()
        .expect("the facts list no surface hosts");
    let views: Vec<u64> = surfaces
        .iter()
        .filter_map(|surface| surface["view"].as_u64())
        .collect();
    assert_eq!(
        views,
        vec![lower.0 as u64, upper.0 as u64],
        "the hosts are not listed from the bottom"
    );
    assert_eq!(surfaces[0]["hidden"], true);
    assert_eq!(surfaces[1]["hidden"], false);
    let scale = scale_of(window.0).expect("the window has no scale");
    for (surface, listed) in [(&lower, &surfaces[0]), (&upper, &surfaces[1])] {
        let frame = window_rect(surface.window()).expect("the host has no frame");
        let mut corners = [
            POINT {
                x: frame.left,
                y: frame.top,
            },
            POINT {
                x: frame.right,
                y: frame.bottom,
            },
        ];
        let _mapped = unsafe { MapWindowPoints(None, Some(window.0), &mut corners) };
        let expected = [
            f64::from(corners[0].x) / scale,
            f64::from(corners[0].y) / scale,
            f64::from(corners[1].x - corners[0].x) / scale,
            f64::from(corners[1].y - corners[0].y) / scale,
        ];
        for (key, value) in ["x", "y", "width", "height"].into_iter().zip(expected) {
            let read = listed[key].as_f64().expect("the host has no frame value");
            assert!(
                (read - value).abs() < 0.01,
                "{key} of {listed} is not {value}"
            );
        }
    }
}
