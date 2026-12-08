use std::sync::Arc;
use std::sync::mpsc;

use ::windows::UI::Notifications::NotificationSetting;
use ::windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyW};
use ::windows::core::HSTRING;

use super::super::application_identifier;
use super::*;

/// The application identifier of the toasts of the tests, which no application uses.
const TEST_APPLICATION: &str = "app.soksak.test.notifications";

// contract: platform.windows.notifications.toast-content
#[test]
fn the_toast_holds_the_title_and_the_body_as_escaped_text() {
    assert_eq!(
        toast_xml("a <b> & \"c\"", "it's"),
        "<toast><visual><binding template=\"ToastGeneric\"><text>a &lt;b&gt; &amp; &quot;c&quot;</text><text>it&apos;s</text></binding></visual></toast>"
    );
}

// contract: platform.windows.notifications.authorization-of-the-setting
#[test]
fn only_the_enabled_setting_authorizes_the_toasts() {
    assert_eq!(authorization(NotificationSetting::Enabled), "authorized");
    for setting in [
        NotificationSetting::DisabledForApplication,
        NotificationSetting::DisabledForUser,
        NotificationSetting::DisabledByGroupPolicy,
        NotificationSetting::DisabledByManifest,
    ] {
        assert_eq!(authorization(setting), "denied", "{setting:?}");
    }
    assert_eq!(
        state_event("denied", Some("post: x")),
        r#"{"authorization":"denied","error":"post: x","type":"state"}"#
    );
    assert_eq!(
        identified_event("activated", r#"["main","s1"]"#),
        r#"{"identifier":"[\"main\",\"s1\"]","type":"activated"}"#
    );
}

/// The next event of the receiver, which the system delivers. The wait has no bound of its own: the runner of the tests ends a
/// test that waits beyond its limit.
fn next(events: &mpsc::Receiver<String>) -> String {
    events.recv().expect("an event of the notifications")
}

// contract: platform.windows.notifications.toasts-of-the-application
#[test]
fn a_posted_toast_is_in_the_center_until_the_host_removes_it() {
    let (sender, events) = mpsc::channel();
    let deliver: Deliver = Arc::new(move |event| sender.send(event).expect("the test receives"));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        application_identifier::register(TEST_APPLICATION).expect("register the test application");
        start_with(TEST_APPLICATION, deliver, false).expect("start");
        assert_eq!(
            start_with(TEST_APPLICATION, Arc::new(|_| {}), false),
            Err("system notifications are already started".to_string())
        );
        // Windows keeps the setting of an application from its first toast on, so the first run of the test reads no
        // decision and a later run reads the setting that the first toast made.
        let first = next(&events);
        assert!(
            [
                state_event("notDetermined", None),
                state_event("authorized", None)
            ]
            .contains(&first),
            "the first state {first}"
        );
        let identifier = r#"["main","s1"]"#;
        post(identifier, "Build", "done").expect("post");
        assert_eq!(next(&events), identified_event("posted", identifier));
        if first == state_event("notDetermined", None) {
            assert_eq!(next(&events), state_event("authorized", None));
        }
        assert_eq!(
            delivered_list().expect("history"),
            r#"[{"body":"done","identifier":"[\"main\",\"s1\"]","title":"Build"}]"#
        );
        post(identifier, "Build", "failed").expect("replace");
        assert_eq!(next(&events), identified_event("posted", identifier));
        assert_eq!(
            delivered_list().expect("history"),
            r#"[{"body":"failed","identifier":"[\"main\",\"s1\"]","title":"Build"}]"#
        );
        // The system calls the activation handler of the toast when the person presses it.
        activated(identifier);
        assert_eq!(next(&events), identified_event("activated", identifier));
        remove(identifier).expect("remove");
        assert_eq!(delivered_list().expect("history"), "[]");
        activated(identifier);
        assert_eq!(
            events.try_recv(),
            Err(mpsc::TryRecvError::Empty),
            "the activation of a removed toast delivers nothing"
        );
        remove(identifier).expect("a second removal changes nothing");
    }));
    stop();
    // SAFETY: the path lives during the call.
    let deleted = unsafe {
        RegDeleteKeyW(
            HKEY_CURRENT_USER,
            &HSTRING::from(application_identifier::registration_key(TEST_APPLICATION)),
        )
    };
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
    deleted
        .ok()
        .expect("remove the registration of the test application");
}
