use super::Windows;
use crate::platform::Platform;

// Windows activates no application at launch, so the launch without activation keeps the builder and an activation that
// ignores other applications is refused with the operation that the system lacks.
// contract: tauriv2.windows.launch-activation-ignoring-other-apps-is-refused
#[test]
fn an_activation_that_ignores_other_applications_is_refused_on_windows() {
    assert!(
        Windows
            .launch_activation(tauri::Builder::default(), false)
            .is_ok()
    );
    assert_eq!(
        Windows
            .launch_activation(tauri::Builder::default(), true)
            .err(),
        Some(
            "launch activation that ignores other applications is not implemented on windows"
                .to_string()
        )
    );
}
