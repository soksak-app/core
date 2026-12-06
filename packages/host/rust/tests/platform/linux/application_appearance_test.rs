//! The application appearance of the Linux module (src/platform/linux/application_appearance.rs) against the Settings portal of the
//! session bus of the display session.

/// Reads the color scheme of the Settings portal with gdbus, the D-Bus tool of GLib: 1 is dark.
fn portal_color_scheme() -> Result<String, String> {
    let output = std::process::Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance",
            "color-scheme",
        ])
        .output()
        .map_err(|error| format!("gdbus did not start: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "gdbus did not read the color scheme of the Settings portal: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

// The dark flag is the color scheme of the Settings portal, and the process holds one observer: an observer that starts while
// another one runs is refused.
// contract: platform.linux.appearance-is-the-portal-scheme-with-one-observer
pub fn the_appearance_is_the_scheme_of_the_portal_and_has_one_observer() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let dark = platform.application_appearance_dark()?;
    let scheme = portal_color_scheme()?;
    if dark != (scheme == "(<<uint32 1>>,)") {
        return Err(format!(
            "the appearance is dark {dark}, while the Settings portal answers {scheme}"
        ));
    }
    platform.watch_appearance(Box::new(|_| {}))?;
    match platform.watch_appearance(Box::new(|_| {})) {
        Err(error) if error == "the application appearance is already watched" => Ok(()),
        other => Err(format!("a second observer answered {other:?}")),
    }
}
