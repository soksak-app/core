//! The X11 display check of the Linux module (src/platform/linux/display.rs) against the display that GTK opened on the X server of
//! the test (docs/spec/hosts.md#x11-display).

// The default display that GTK opened on the X server is an X11 display, so the check passes.
// contract: platform.linux.display-check-passes-on-x11
pub fn the_display_of_the_x_server_passes_the_check() -> Result<(), String> {
    soksak_host::platform::check_display()
}
