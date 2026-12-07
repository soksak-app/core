use super::Linux;
use crate::platform::Platform;

// Linux has no activation of an application, so the launch without activation keeps the builder and an activation that
// ignores other applications is refused with the operation that the system lacks.
// contract: tauriv2.linux.launch-activation-ignoring-other-apps-is-refused
#[test]
fn an_activation_that_ignores_other_applications_is_refused_on_linux() {
    assert!(
        Linux
            .launch_activation(tauri::Builder::default(), false)
            .is_ok()
    );
    assert_eq!(
        Linux
            .launch_activation(tauri::Builder::default(), true)
            .err(),
        Some(
            "launch activation that ignores other applications is not implemented on linux"
                .to_string()
        )
    );
}
