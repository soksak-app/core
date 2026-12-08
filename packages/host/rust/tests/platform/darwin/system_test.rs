//! The tests of the system facts of the macOS module (src/platform/darwin/system.rs) against the native library on a real window.

use std::ffi::c_char;
use std::ffi::c_void;

use super::titled_window::TitledWindow;

unsafe extern "C" {
    fn sp_input_virtual_enter(window: *mut c_void) -> bool;
    fn sp_input_virtual_end(reason: *const c_char);
}

// While a window of the application is the virtual key window, NSApplication isActive answers YES inside the application, but the
// application is not the active application of the system, and the host reports the activity of the system, as the Go host of
// macOS reports it.
// contract: platform.darwin.virtual-key-window-leaves-the-application-inactive
pub fn the_virtual_key_window_leaves_the_application_inactive() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TitledWindow::new()?;
    if platform.application_active()? {
        return Err(
            "the test process is the active application of the system, so no window can become the virtual key window".into(),
        );
    }
    // SAFETY: the test runs on the main thread, and the window is open.
    if !unsafe { sp_input_virtual_enter(window.0) } {
        return Err("the window did not become the virtual key window".into());
    }
    let active = platform.application_active();
    // SAFETY: the test runs on the main thread; the reason is a static text.
    unsafe { sp_input_virtual_end(c"test end".as_ptr()) };
    match active? {
        false => Ok(()),
        true => Err(
            "the host reported the application as active while only its virtual key window answered as active".into(),
        ),
    }
}
