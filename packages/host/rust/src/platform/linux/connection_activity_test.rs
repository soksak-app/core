use super::connection_activity::hold_connection_activity;

unsafe extern "C" {
    fn sp_connection_activity_held() -> bool;
}

// A hold holds the activity of the library until a release, and a call that requests the current state changes nothing.
// contract: platform.linux.connection-activity-hold-until-release
#[test]
fn a_hold_holds_the_connection_activity_until_its_release() {
    super::native::start().unwrap();
    for (held, want) in [(true, true), (true, true), (false, false), (false, false)] {
        hold_connection_activity(held).unwrap();
        // SAFETY: the function takes no arguments and reads the flag under the lock of the library.
        let got = unsafe { sp_connection_activity_held() };
        assert_eq!(
            got, want,
            "after a hold of {held} the activity is held {got}, want {want}"
        );
    }
}
