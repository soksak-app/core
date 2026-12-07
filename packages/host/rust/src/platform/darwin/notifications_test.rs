use super::notifications::{post, remove};

// A post and a removal with a NUL byte in a text are refused before the library. The start of the notifications needs the
// notification center of an application bundle, which the test process has not.
// contract: platform.darwin.notifications-start-once-and-refuse-a-nul
#[test]
fn a_notification_text_with_a_nul_is_refused() {
    for (answer, want) in [
        (
            post("n\0", "Title", "Body"),
            "notification identifier contains a NUL byte",
        ),
        (
            post("n2", "Ti\0tle", "Body"),
            "notification title contains a NUL byte",
        ),
        (
            post("n2", "Title", "Bo\0dy"),
            "notification body contains a NUL byte",
        ),
        (remove("n\0"), "notification identifier contains a NUL byte"),
    ] {
        assert_eq!(answer, Err(want.to_string()));
    }
}
