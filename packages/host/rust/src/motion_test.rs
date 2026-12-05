use std::sync::Arc;

use super::get;
use crate::framework::Manager;
use crate::test_framework::FixtureFrontend;
use crate::windows::{WindowData, Windows, register_records};

// The reduced motion override of a window is the platform value until it is set, and the motion command answers the override that
// the window record holds (docs/spec/endpoint.md#diagnostic-builds).
// contract: diagnostics.motion.override-is-the-platform-value-until-set
#[test]
fn the_motion_override_is_the_platform_value_until_the_record_holds_one() {
    let app = crate::test_framework::application();
    let window = app
        .webview_of(Arc::new(FixtureFrontend::named("motion")), "motion")
        .window();
    let records = Arc::new(WindowData::default());
    let windows = Windows::default();
    register_records(&windows, "motion", records.clone());
    app.manage(windows);
    assert_eq!(get(&window), Ok(None), "a new window has an override");
    *records.motion.0.lock().unwrap() = Some(true);
    assert_eq!(get(&window), Ok(Some(true)));
    *records.motion.0.lock().unwrap() = None;
    assert_eq!(get(&window), Ok(None));
}

// A window that the host does not hold has no override to read, and the read names the failure.
// contract: diagnostics.motion.window-not-held-has-no-override
#[test]
fn a_window_that_the_host_does_not_hold_has_no_motion_override() {
    let app = crate::test_framework::application();
    app.manage(Windows::default());
    let window = app
        .webview_of(Arc::new(FixtureFrontend::named("unknown")), "unknown")
        .window();
    assert!(
        get(&window).is_err(),
        "an unknown window answered an override"
    );
}
