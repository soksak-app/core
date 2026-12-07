use super::connection_activity::hold_connection_activity;
use super::events::{pull, set_policy};

/// Releases the activity when the test ends, also after a failed assertion.
struct Release;

impl Drop for Release {
    fn drop(&mut self) {
        hold_connection_activity(false);
    }
}

/// The number of times record stands in bytes.
fn count(bytes: &[u8], record: &str) -> usize {
    bytes
        .windows(record.len())
        .filter(|window| *window == record.as_bytes())
        .count()
}

// A hold begins the activity of the process once, a hold while it is held changes nothing, and a release ends it once; the
// library records each change as the event native.connection.activity.
// contract: platform.darwin.connection-activity-hold-until-release
#[test]
fn a_hold_holds_the_connection_activity_until_its_release() {
    set_policy([2, -1, -1, -1, -1]).expect("the policy of info lifecycle events");
    let _release = Release;
    let mut buffer = vec![0u8; 1 << 16];
    pull(&mut buffer).expect("the pull before the holds");
    for (held, events, record) in [
        (true, 1, r#"native.connection.activity{"held":true}"#),
        (true, 0, r#"native.connection.activity{"held":true}"#),
        (false, 1, r#"native.connection.activity{"held":false}"#),
        (false, 0, r#"native.connection.activity{"held":false}"#),
    ] {
        hold_connection_activity(held);
        let size = pull(&mut buffer).expect("the pull after a hold");
        assert_eq!(
            count(&buffer[..size], record),
            events,
            "the events {record} that a hold of {held} recorded"
        );
    }
}
