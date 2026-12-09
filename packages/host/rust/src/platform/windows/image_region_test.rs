use super::*;

use ::windows::Win32::Foundation::RECT;
use ::windows::Win32::Graphics::Gdi::SIMPLEREGION;
use ::windows::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GetClassNameW, GetParent, IsWindow};

use super::super::tests::{TestSurface, is_shown, main_window, rect, require_region, whole};
use super::super::{
    place_surface, set_surface_hidden_handle, set_surface_layer, set_surface_overlays,
};
use crate::platform::DOMOverlay;
use crate::platform::windows::window::tests::hold_desktop;

/// An image region of surface, whose events the test ignores.
fn test_image(surface: &TestSurface) -> Handle {
    create_image(surface.0, "region", Box::new(|_| {}), None)
        .expect("the image region was not created")
}

/// Places surface shown at 400 × 300 pixels, 40 and 30 pixels from the origin of the page, and returns the scale of its window.
fn place_shown(surface: &TestSurface, parent: HWND) -> f64 {
    let scale = scale_of(parent).expect("the window has no scale");
    place_surface(
        surface.0,
        40.0 / scale,
        30.0 / scale,
        400.0 / scale,
        300.0 / scale,
    )
    .expect("the host was not placed");
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    scale
}

/// The frame of window in the client area of its parent, in pixels.
fn frame_in_parent(window: HWND) -> RECT {
    let frame = window_rect(window).expect("the window has no frame");
    let parent = unsafe { GetParent(window) }.expect("the window has no parent");
    let mut at = POINT {
        x: frame.left,
        y: frame.top,
    };
    assert!(
        unsafe { ScreenToClient(parent, &mut at) }.as_bool(),
        "the frame was not converted"
    );
    rect(
        at.x,
        at.y,
        at.x + frame.right - frame.left,
        at.y + frame.bottom - frame.top,
    )
}

fn insets(left: f64, top: f64, right: f64, bottom: f64) -> Insets {
    Insets {
        left,
        top,
        right,
        bottom,
    }
}

// contract: platform.windows.image-region.view-beside-its-host
#[test]
fn the_view_of_an_image_region_is_a_hidden_layered_window_directly_above_its_host() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let other = TestSurface::new(&window);
    let image = test_image(&surface);
    let view = hwnd(image);
    let mut name = [0u16; 64];
    let length = unsafe { GetClassNameW(view, &mut name) } as usize;
    assert_eq!(
        String::from_utf16_lossy(&name[..length]),
        "soksak-image-region"
    );
    assert_eq!(
        unsafe { GetParent(view) }.ok(),
        Some(window.0),
        "the parent of the view is not the parent of its host"
    );
    assert_eq!(
        unsafe { GetWindow(view, GW_HWNDNEXT) }.ok(),
        Some(surface.window()),
        "the window below the view is not its host"
    );
    assert!(
        unsafe { GetWindowLongPtrW(view, GWL_EXSTYLE) } & WS_EX_LAYERED.0 as isize != 0,
        "the view is no layered window"
    );
    assert!(!is_shown(view), "a new view shows");
    assert_eq!(
        image_raster(image).expect("the raster was not read"),
        None,
        "a region that was never placed has a raster"
    );
    assert!(
        !image_surface_placed(image).expect("the surface place was not read"),
        "the surface of a host that was never placed is placed"
    );
    assert!(
        create_image(image, "region", Box::new(|_| {}), None).is_err(),
        "a view is accepted as a surface host"
    );
    assert!(
        create_image(other.0, "", Box::new(|_| {}), None).is_err(),
        "a region without a name is accepted"
    );
    set_surface_layer(surface.0, 30).expect("the host did not take its layer");
    assert_eq!(
        unsafe { GetWindow(view, GW_HWNDNEXT) }.ok(),
        Some(surface.window()),
        "after the layer of the host the window below the view is not its host"
    );
}

// contract: platform.windows.image-region.placed-in-pixels
#[test]
fn an_image_region_is_placed_at_its_insets_in_the_pixels_of_its_host() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let scale = place_shown(&surface, window.0);
    let image = test_image(&surface);
    let view = hwnd(image);
    let placed = insets(10.0 / scale, 20.0 / scale, 30.0 / scale, 40.0 / scale);
    place_image(image, placed, true).expect("the region was not placed");
    let host = frame_in_parent(surface.window());
    assert_eq!(
        frame_in_parent(view),
        rect(
            host.left + 10,
            host.top + 20,
            host.right - 30,
            host.bottom - 40
        ),
        "the view lies elsewhere"
    );
    assert!(is_shown(view), "a placed and visible region does not show");
    let raster = image_raster(image)
        .expect("the raster was not read")
        .expect("a placed region has no raster");
    assert_eq!(
        (raster.width, raster.height, raster.scale),
        (360, 240, scale)
    );
    assert!(
        image_surface_placed(image).expect("the surface place was not read"),
        "the surface of a placed host is not placed"
    );
    place_image(image, placed, false).expect("the region was not placed");
    assert!(!is_shown(view), "a region placed without its show shows");
    place_image(image, insets(300.0 / scale, 0.0, 300.0 / scale, 0.0), true)
        .expect("the region was not placed");
    assert!(!is_shown(view), "a region without a pixel on a side shows");
    assert_eq!(
        image_raster(image).expect("the raster was not read"),
        None,
        "a region without a pixel on a side has a raster"
    );
    for inset in [f64::NAN, f64::INFINITY] {
        let refused = place_image(image, insets(inset, 0.0, 0.0, 0.0), true)
            .expect_err("an inset that is not finite was accepted");
        assert!(refused.contains("not finite"), "{refused}");
    }
}

// contract: platform.windows.image-region.carried-by-its-host
#[test]
fn the_host_carries_its_image_regions() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let scale = place_shown(&surface, window.0);
    let image = test_image(&surface);
    let view = hwnd(image);
    place_image(
        image,
        insets(10.0 / scale, 20.0 / scale, 30.0 / scale, 40.0 / scale),
        true,
    )
    .expect("the region was not placed");
    let before = frame_in_parent(view);
    place_surface(
        surface.0,
        140.0 / scale,
        80.0 / scale,
        400.0 / scale,
        300.0 / scale,
    )
    .expect("the host was not placed");
    assert_eq!(
        frame_in_parent(view),
        rect(
            before.left + 100,
            before.top + 50,
            before.right + 100,
            before.bottom + 50
        ),
        "the view did not follow the move of its host"
    );
    set_surface_hidden_handle(surface.0, true).expect("the host did not hide");
    assert!(!is_shown(view), "the view of a hidden host shows");
    set_surface_hidden_handle(surface.0, false).expect("the host did not show");
    assert!(is_shown(view), "the view of a shown host stays hidden");
    let right = DOMOverlay {
        insets: insets(200.0 / scale, 0.0, 0.0, 0.0),
        visible: true,
    };
    set_surface_overlays(surface.0, &[right]).expect("the overlays were not set");
    // The overlay leaves out the host from 200 pixels on; the view starts at 10 pixels.
    require_region(
        view,
        "an overlay over the right half of the host",
        SIMPLEREGION,
        rect(0, 0, 190, 240),
    );
    unsafe { DestroyWindow(surface.window()) }.expect("the host was not destroyed");
    assert!(
        !unsafe { IsWindow(Some(view)) }.as_bool(),
        "the view outlives its host"
    );
    assert!(
        image_facts(image).is_err(),
        "the region of a closed host answers its facts"
    );
}

// contract: platform.windows.image-region.facts-and-close
#[test]
fn the_facts_of_an_image_region_and_its_close() {
    let _desktop = hold_desktop();
    let (window, _main) = main_window(whole());
    let surface = TestSurface::new(&window);
    let scale = place_shown(&surface, window.0);
    let image = test_image(&surface);
    let view = hwnd(image);
    place_image(
        image,
        insets(10.0 / scale, 20.0 / scale, 30.0 / scale, 40.0 / scale),
        true,
    )
    .expect("the region was not placed");
    set_image_background(image, true).expect("the background was not set");
    let text = image_facts(image).expect("the facts were not read");
    let facts: serde_json::Value = serde_json::from_str(&text).expect("the facts are no JSON");
    let number = |path: &str| {
        facts
            .pointer(path)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(f64::NAN)
    };
    let near = |got: f64, want: f64| (got - want).abs() < 0.06;
    // The facts read whether the view and each window above it show, as the other systems read the visibility of a view.
    let visible = unsafe { IsWindowVisible(view) }.as_bool();
    assert!(
        near(number("/frame/x"), 50.0 / scale)
            && near(number("/frame/y"), 50.0 / scale)
            && near(number("/frame/width"), 360.0 / scale)
            && near(number("/frame/height"), 240.0 / scale)
            && facts["visible"] == visible
            && facts["placed"] == true
            && facts["focused"] == false
            && facts["blurred"] == true
            && near(number("/surfaceScale"), scale)
            && near(number("/layer/contentsScale"), scale)
            && facts["error"].is_null(),
        "the facts are {text}"
    );
    close_image(image).expect("the region was not closed");
    assert!(
        !unsafe { IsWindow(Some(view)) }.as_bool(),
        "a closed region keeps its view"
    );
    let refused = image_facts(image).expect_err("a closed region answered its facts");
    assert!(refused.contains("no image region"), "{refused}");
}
