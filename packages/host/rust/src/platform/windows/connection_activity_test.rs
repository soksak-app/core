use super::super::super::Platform;
use super::super::Windows;

// The hold and the release set the power throttling of the process and repeat without failure. Windows 10 answers no query of
// the state: GetProcessInformation refuses ProcessPowerThrottling with ERROR_INVALID_PARAMETER there, so the test judges the
// answers of the system to the settings.
// contract: platform.windows.endpoint.connection-activity-turns-off-power-throttling
#[test]
fn the_connection_activity_turns_off_the_power_throttling() {
    for held in [true, true, false, false] {
        assert_eq!(
            Windows.hold_connection_activity(held),
            Ok(()),
            "held {held}"
        );
    }
}
