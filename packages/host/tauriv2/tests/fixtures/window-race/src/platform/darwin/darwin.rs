//! The macOS operations of the fixture.

/// The address of the `NSWindow` of the window.
pub fn native_window(window: &tauri::Window) -> Result<usize, String> {
    window
        .ns_window()
        .map(|address| address as usize)
        .map_err(|error| error.to_string())
}

/// The launch leaves the activation to the system, as the host does (docs/spec/hosts.md#launch-activation).
pub fn launch(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
        .activate_ignoring_other_apps(soksak_host_tauriv2::launch_activates_ignoring_other_apps())
}

/// Makes the application an accessory application, which has no Dock icon and never becomes the active application by
/// itself.
pub fn run_in_background(app: &mut tauri::App) {
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}
