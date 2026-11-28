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
// contract: page.start.snapshot-without-common-settings-fails-the-background
#[test]
fn a_snapshot_without_common_settings_fails_the_window_background() {
    assert!(
        window_background(&json!({})).is_err(),
        "a snapshot without common settings took a background"
    );
}

// A background that is not of the form #rrggbb is refused, and the error names the value, as the Go host does (host parity).
// contract: page.start.window-background-from-stored-theme, window.background.port-refuses-non-rrggbb
#[test]
fn a_background_not_of_the_form_rrggbb_is_refused_with_the_value() {
    assert_eq!(
        super::parse_hex("#123"),
        Err("colour \"#123\" is not of the form #rrggbb".to_string())
    );
    assert_eq!(
        super::parse_hex("red"),
        Err("colour \"red\" is not of the form #rrggbb".to_string())
    );
    assert_eq!(
        super::parse_hex("#+12345"),
        Err("colour \"#+12345\": invalid digit found in string".to_string())
    );
    assert_eq!(
        super::parse_hex("#0a0B0c"),
        Ok(Color(0x0a, 0x0b, 0x0c, 255))
    );
}
