//! The Linux operations of the fixture.

use gtk::glib::translate::ToGlibPtr;

/// The address of the `GtkWindow` of the window, the native window that the host passes to the native library; tao creates a
/// `GtkApplicationWindow`, a subclass of it.
pub fn native_window(window: &tauri::Window) -> Result<usize, String> {
    let gtk_window = window.gtk_window().map_err(|error| error.to_string())?;
    // The window holds the GtkApplicationWindow until it closes, so the address stays valid after this reference drops.
    let address: *mut gtk::ffi::GtkApplicationWindow = gtk_window.to_glib_none().0;
    Ok(address as usize)
}

/// Linux has no activation of an application, and the window manager decides which window takes the focus, so the launch
/// needs no step (docs/spec/hosts.md#launch-activation).
pub fn launch(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
}

/// Linux has no activation policy: an application has no Dock icon to hide, and the hidden windows of the fixture take no focus.
pub fn run_in_background(_app: &mut tauri::App) {}
