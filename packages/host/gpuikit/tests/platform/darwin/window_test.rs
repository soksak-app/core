//! Tests of the native window of a view of the GPUI platform, which the target tests/platform/darwin/darwin_window_test.rs
//! runs on the main thread of its process.

use std::ffi::c_void;

use objc2::runtime::{AnyClass, AnyObject};
use objc2::{ClassType, MainThreadMarker, msg_send, rc::Retained};
use objc2_app_kit::NSView;
use objc2_foundation::NSRect;
use soksak_host_gpuikit::platform::darwin::{compose_for_test, window_pointer_for_test};

// contract: gpuikit.platform.view-outside-a-window-has-no-window
pub fn a_view_outside_a_window_has_no_native_window() -> Result<(), String> {
    if MainThreadMarker::new().is_none() {
        return Err("the test runs off the main thread".to_string());
    }
    // A view that no window holds: its native window is an error, which the callers propagate.
    let view: Retained<NSView> = unsafe { msg_send![NSView::class(), new] };
    match window_pointer_for_test(&view) {
        Err(_) => Ok(()),
        Ok(pointer) => Err(format!(
            "a view outside a window has the window pointer {pointer:?}"
        )),
    }
}

/// Each operation of the host on a web view reads its platform web view (the WKWebView, its content controller and its window).
/// A read that kept a reference of the WKWebView kept every closed modal web view and its web process, one more at each open of a
/// modal. Reads of the platform web view leave the retain counts of the three objects as they were.
// contract: gpuikit.platform.platform-web-view-read-keeps-no-reference
pub fn a_closed_web_view_ends_after_reads_of_its_platform_web_view() -> Result<(), String> {
    let (before, after) =
        soksak_host_gpuikit::platform::darwin::retains_around_platform_reads_for_test(3)?;
    if before != after {
        return Err(format!(
            "three reads of the platform web view changed the retain counts of the web view, its controller and its window from {before:?} to {after:?}"
        ));
    }
    Ok(())
}

/// The open of each window reads the raw WKWebView of its main web view and the window of its content view, and gives both to the
/// host library, which keeps them without a reference. A read that kept a reference kept the window and its main web view after the
/// close of the window. Reads of both leave the retain counts of the WKWebView and the window as they were.
// contract: gpuikit.platform.window-read-keeps-no-reference
pub fn a_closed_window_ends_after_reads_of_its_window_and_main_web_view() -> Result<(), String> {
    let (before, after) =
        soksak_host_gpuikit::platform::darwin::retains_around_window_reads_for_test(3)?;
    if before != after {
        return Err(format!(
            "three reads of the raw web view and the window changed the retain counts of the web view and the window from {before:?} to {after:?}"
        ));
    }
    Ok(())
}

/// A new NSWindow of the test whose content view is a new view of the AppKit class class, and the content view.
fn window_with_content(
    class: &std::ffi::CStr,
) -> Result<(Retained<objc2_app_kit::NSWindow>, Retained<AnyObject>), String> {
    let mtm = MainThreadMarker::new().ok_or("the test runs off the main thread")?;
    let class = AnyClass::get(class).ok_or("AppKit has no class of the content view")?;
    // SAFETY: a new window on the main thread, which the test owns and closes.
    let window = unsafe { objc2_app_kit::NSWindow::new(mtm) };
    // SAFETY: the test closes the window itself, so AppKit must not release it a second time.
    unsafe { window.setReleasedWhenClosed(false) };
    // SAFETY: new of an NSView subclass gives a view that the caller owns.
    let content: Retained<AnyObject> = unsafe { msg_send![class, new] };
    // SAFETY: content is an NSView, which the window takes as its content view on the main thread.
    let _: () = unsafe { msg_send![&*window, setContentView: &*content] };
    Ok((window, content))
}

/// The composition of K2 lies in the content view of GPUI above its other views, with the bounds of the content view, and a second
/// open gives the same view (docs/spec/hosts.md#gpuikit-decisions). An NSTextView stands for the view of GPUI: both take the first
/// responder. A content view that takes none is refused, because the keyboard of the workbench would have no view below the
/// composition.
// contract: gpuikit.platform.darwin-composition-lies-above-the-gpui-view
pub fn the_composition_lies_above_the_view_of_gpui() -> Result<(), String> {
    let (plain, _) = window_with_content(c"NSView")?;
    let refused = compose_for_test(Retained::as_ptr(&plain) as *mut c_void);
    plain.close();
    match refused {
        Err(error) if !error.is_empty() => {}
        Err(_) => return Err("the refusal of a plain content view names no reason".to_string()),
        Ok(view) => {
            return Err(format!(
                "a content view that takes no first responder got the composition {view:?}"
            ));
        }
    }

    let (window, content) = window_with_content(c"NSTextView")?;
    let result = composition_of(Retained::as_ptr(&window) as *mut c_void, &content);
    window.close();
    result
}

/// Checks the composition that the open places in the window pointer, whose content view is content.
fn composition_of(pointer: *mut c_void, content: &Retained<AnyObject>) -> Result<(), String> {
    let composition = compose_for_test(pointer)?;
    // SAFETY: the composition is a live NSView of the window, which the window holds until its close below.
    let view: &AnyObject = unsafe { &*(composition as *const AnyObject) };
    let superview: Option<Retained<AnyObject>> = unsafe { msg_send![view, superview] };
    if superview.as_deref().map(|parent| parent as *const AnyObject)
        != Some(Retained::as_ptr(content))
    {
        return Err("the composition does not lie in the content view".to_string());
    }
    let subviews: Retained<AnyObject> = unsafe { msg_send![&**content, subviews] };
    let last: Option<Retained<AnyObject>> = unsafe { msg_send![&*subviews, lastObject] };
    if last.as_deref().map(|top| top as *const AnyObject) != Some(view as *const AnyObject) {
        return Err("the composition does not lie above the other views of the content view".to_string());
    }
    let frame: NSRect = unsafe { msg_send![view, frame] };
    let bounds: NSRect = unsafe { msg_send![&**content, bounds] };
    if frame != bounds {
        return Err(format!(
            "the composition has the frame {frame:?}, not the bounds {bounds:?} of the content view"
        ));
    }
    let again = compose_for_test(pointer)?;
    if again != composition {
        return Err(format!(
            "a second open gave the view {again:?}, not the composition {composition:?}"
        ));
    }
    Ok(())
}
