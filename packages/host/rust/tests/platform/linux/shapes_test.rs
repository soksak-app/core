//! The shapes of the Linux module (src/platform/linux/shapes.rs) against the native library and a real GTK window on the X server.

use super::gtk_window::TestWindow;

// A shape is a child of the composition of a window, so a window without a registered main web view refuses it with the reason
// that names the missing view.
// contract: platform.linux.shape-needs-a-main-web-view, platform.linux.refused-surface-host-or-shape-is-an-error
pub fn a_window_without_a_main_web_view_refuses_a_shape() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    match platform.create_shape(window.window, (10.0, 10.0, 40.0, 20.0)) {
        Err(error)
            if error
                == "the window has no registered main web view and no native view for a shape" =>
        {
            Ok(())
        }
        other => Err(format!(
            "a window without a main web view answered the shape {other:?}"
        )),
    }
}
