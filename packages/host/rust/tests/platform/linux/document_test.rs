//! The diagnostic operations of the document regions of the Linux module (src/platform/linux/document.rs) against the shared native
//! library and a real GTK window on the X server.

use super::gtk_window::TestWindow;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
}

// The covered drawing of the document regions of a window that the library applies is no error, and one that it refuses, for a
// handle that names no window or for the handle 0, is an error.
// contract: platform.linux.refused-covered-drawing-is-an-error
pub fn a_covered_drawing_is_applied_to_a_window_and_refused_without_one() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    // SAFETY: the window holds the GtkFixed of TestWindow, a widget that is no window.
    let fixed = unsafe { gtk_bin_get_child(window.window as *mut std::ffi::c_void) } as usize;
    platform.draw_documents_covered(window.window, true)?;
    platform.draw_documents_covered(window.window, false)?;
    for (handle, name) in [(fixed, "a widget that is no window"), (0, "the handle 0")] {
        match platform.draw_documents_covered(handle, true) {
            Err(reason)
                if reason
                    == "the covered drawing names no window: the application log states the reason" =>
                {}
            other => return Err(format!("the covered drawing of {name} answered {other:?}")),
        }
    }
    Ok(())
}

// The viewport marker answers the color and the width of its border that the library writes, and a marker that the library refuses
// is an error with the text of the library: the start of a marker without a document view, and a marker of a handle that names no
// open document region.
// contract: platform.linux.viewport-marker-answers-the-library
pub fn the_viewport_marker_answers_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let marker = platform.document_viewport_marker(None, false)?;
    if marker.enabled || marker.color != [0, 255, 255] || marker.border_width_pt != 2.0 {
        return Err(format!(
            "the stop of the marker without a document view answered {marker:?}, want a stopped cyan border of 2 points"
        ));
    }
    let window = TestWindow::shown(40, 40);
    for (document, enabled, reason) in [
        (
            None,
            true,
            "document viewport marker failed: the document view is required to enable the viewport marker",
        ),
        (
            Some(window.window),
            true,
            "document viewport marker failed: the document view is closed",
        ),
    ] {
        match platform.document_viewport_marker(document, enabled) {
            Err(error) if error == reason => {}
            other => {
                return Err(format!(
                    "the marker of {document:?} answered {other:?}, want the error {reason:?}"
                ));
            }
        }
    }
    Ok(())
}
