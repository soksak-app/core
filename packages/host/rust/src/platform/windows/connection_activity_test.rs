use super::super::super::Platform;
use super::super::Windows;

use crate::event_log::Level;
use crate::event_record::buffered_levels;

/// Releases the activity when the test ends, also after a failed assertion.
struct Release;

impl Drop for Release {
    fn drop(&mut self) {
        if let Err(error) = Windows.hold_connection_activity(false) {
            eprintln!("the release of the connection activity failed: {error}");
        }
    }
}

// The hold and the release set the power throttling of the process and repeat without failure, and each change of the state
// records native.connection.activity with held, while a request of the current state records nothing. Windows 10 answers no query
// of the throttling: GetProcessInformation refuses ProcessPowerThrottling with ERROR_INVALID_PARAMETER there, so the test judges
// the answers of the system to the settings.
// contract: platform.windows.endpoint.connection-activity-turns-off-power-throttling
#[test]
fn the_connection_activity_turns_off_the_power_throttling() {
    let _release = Release;
    let before = buffered_levels("native.connection.activity").len();
    for held in [true, true, false, false] {
        assert_eq!(
            Windows.hold_connection_activity(held),
            Ok(()),
            "held {held}"
        );
    }
    let recorded = buffered_levels("native.connection.activity").split_off(before);
    assert_eq!(
        recorded,
        [
            (Level::Info, serde_json::json!({"held": true})),
            (Level::Info, serde_json::json!({"held": false}))
        ],
        "the records of the hold and the release"
    );
}
