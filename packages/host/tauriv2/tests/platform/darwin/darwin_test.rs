use super::Darwin;
use crate::platform::Platform;

// macOS activates an application through Tauri, so the launch activation gives the builder the choice of the host whether it
// ignores other applications, and neither choice is refused.
// contract: tauriv2.darwin.launch-activation-is-the-framework-activation
#[test]
fn the_launch_activation_is_the_activation_of_tauri_on_macos() {
    for ignore_other_apps in [false, true] {
        if let Err(error) = Darwin.launch_activation(tauri::Builder::default(), ignore_other_apps) {
            panic!(
                "the launch activation that ignores other applications {ignore_other_apps} failed: {error}"
            );
        }
    }
}
