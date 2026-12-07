//! The application appearance of the macOS module (src/platform/darwin/application_appearance.rs) against the effective appearance
//! of the application object, which the library reads on the main thread.

use soksak_host_test_support::platform::surface_drawing::handle_event;

/// Whether the system appearance is dark: `defaults read -g AppleInterfaceStyle` prints Dark then and fails in the light appearance.
fn system_dark() -> Result<bool, String> {
    let output = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .map_err(|error| format!("defaults did not start: {error}"))?;
    Ok(output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "Dark")
}

// The dark flag is the appearance of the system, which the application follows, and the process holds one observer: an observer
// that starts while another one runs is refused.
// contract: platform.darwin.appearance-is-the-application-appearance-with-one-observer
pub fn the_appearance_is_the_application_appearance_and_has_one_observer() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    // The library reads the appearance of the application object, which an application has before its first window; the first
    // handled event makes it in the test process.
    handle_event()?;
    let dark = platform.application_appearance_dark()?;
    let system = system_dark()?;
    if dark != system {
        return Err(format!(
            "the appearance is dark {dark}, while the system appearance is dark {system}"
        ));
    }
    platform.watch_appearance(Box::new(|_| {}))?;
    match platform.watch_appearance(Box::new(|_| {})) {
        Err(error) if error == "the application appearance is already watched" => Ok(()),
        other => Err(format!("a second observer answered {other:?}")),
    }
}
