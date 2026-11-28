use super::window_background;
use crate::framework::Color;
use serde_json::json;

// A new window opens with the bg1 of its stored theme and mode, so a light or non-midnight theme opens with its own colour.
// contract: page.start.window-background-from-stored-theme
#[test]
fn a_window_opens_with_the_background_of_its_stored_theme() {
    let snapshot = json!({"common": {"theme": "nord", "mode": "dark"}});
    assert_eq!(
        window_background(&snapshot),
        Ok(Some(Color(0x13, 0x16, 0x1b, 255)))
    );
}

// An unknown stored theme fails the window background, and no colour is substituted for it.
// contract: page.start.window-background-from-stored-theme
#[test]
fn an_unknown_stored_theme_fails_the_window_background() {
    let snapshot = json!({"common": {"theme": "no-such-theme"}});
    assert!(
        window_background(&snapshot).is_err(),
        "an unknown theme took a background"
    );
}

// The first start of a window takes the snapshot read before its creation, and a later start finds no snapshot to take.
// contract: page.start.window-background-from-stored-theme
#[test]
fn the_first_start_takes_the_snapshot_read_before_the_window() {
    let first_starts = std::sync::Mutex::new(std::collections::HashMap::new());
    first_starts
        .lock()
        .unwrap()
        .insert("main".to_string(), Ok(json!({"common": {}})));
    assert_eq!(
        super::take_first_start(&first_starts, "main"),
        Some(Ok(json!({"common": {}})))
    );
    assert_eq!(super::take_first_start(&first_starts, "main"), None);
}

// A snapshot without common settings fails the window background, because the snapshot always carries them.
#[test]
fn a_snapshot_without_common_settings_fails_the_window_background() {
    assert!(
        window_background(&json!({})).is_err(),
        "a snapshot without common settings took a background"
    );
}
