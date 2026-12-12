//! The frame of the host of a layer (surface_shadow.rs): the host of layer 20 cuts its corners and carries a shadow host directly
//! below it, which follows its frame, its showing and its end (docs/spec/native-surfaces.md#surface-host-container).

use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::Graphics::Gdi::COMPLEXREGION;
use ::windows::Win32::UI::HiDpi::GetDpiForWindow;
use ::windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GWL_EXSTYLE, GetWindowLongPtrW, IsWindow, WS_CHILD, WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_VISIBLE,
};

use super::super::tests::{
    TestSurface, child, children_from_top, class_of, is_shown, main_window, rect, region_of, whole,
};
use super::super::{place_surface, set_surface_hidden_handle, set_surface_layer, window_rect};
use crate::platform::windows::window::tests::hold_desktop;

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
