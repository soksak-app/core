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

/// A new NSWindow of the test whose content view is a new view of the AppKit class class, and the content view.
fn window_with_content(
    class: &std::ffi::CStr,
) -> Result<(Retained<objc2_app_kit::NSWindow>, Retained<AnyObject>), String> {
    let mtm = MainThreadMarker::new().ok_or("the test runs off the main thread")?;
    // SAFETY: a new window on the main thread, which the test owns and closes.
    let window = unsafe { objc2_app_kit::NSWindow::new(mtm) };
    // SAFETY: the test closes the window itself, so AppKit must not release it a second time.
    unsafe { window.setReleasedWhenClosed(false) };
    let content = new_view(class)?;
    // SAFETY: content is an NSView, which the window takes as its content view on the main thread.
    let _: () = unsafe { msg_send![&*window, setContentView: &*content] };
    Ok((window, content))
}

/// The composition of K2 lies in the content view of the window above its other views, with the bounds of the content view, and a
/// second open gives the same view (docs/spec/hosts.md#gpuikit-decisions). An NSTextView stands for the view of GPUI: both take the
/// first responder. GPUI keeps the plain content view of AppKit and adds its view as a subview, so the open takes a window whose
/// content view holds the view of GPUI as it takes one whose content view is that view. A window in which no view below the content
/// view takes the first responder is refused, because the keyboard of the workbench would have no view below the composition.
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
    result?;

    // The layout of GPUI: the view that takes the first responder is a subview of the plain content view.
    let (window, content) = window_with_content(c"NSView")?;
    let gpui = new_view(c"NSTextView")?;
    // SAFETY: both are live NSViews on the main thread; the content view retains its new subview.
    let _: () = unsafe { msg_send![&*content, addSubview: &*gpui] };
    let result = composition_of(Retained::as_ptr(&window) as *mut c_void, &content).and_then(|()| {
        let subviews: Retained<AnyObject> = unsafe { msg_send![&*content, subviews] };
        let below: usize = unsafe { msg_send![&*subviews, indexOfObject: &*gpui] };
        let count: usize = unsafe { msg_send![&*subviews, count] };
        if below + 1 >= count {
            return Err(format!(
                "the view of GPUI lies at {below} of {count} subviews of the content view, not below the composition"
            ));
        }
        Ok(())
    });
    window.close();
    result
}

/// A new view of the AppKit class class, which the caller owns.
fn new_view(class: &std::ffi::CStr) -> Result<Retained<AnyObject>, String> {
    let class = AnyClass::get(class).ok_or("AppKit has no class of the view")?;
    // SAFETY: new of an NSView subclass gives a view that the caller owns.
    Ok(unsafe { msg_send![class, new] })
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
