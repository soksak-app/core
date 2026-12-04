use super::*;

use crate::event_record::buffered_events;
use crate::platform::windows::window::tests::{TestWindow, hold_desktop};

// The show of a window that is already shown is no failure and no event of the window, so it records nothing.
// contract: platform.windows.show.show-of-a-shown-window-records-nothing
#[test]
fn the_show_of_a_shown_window_records_nothing() {
    let _desktop = hold_desktop();
    let window = TestWindow::new();
    show_now(window.handle());
    let from = buffered_events().len();
    show_now(window.handle());
    let records: Vec<String> = buffered_events()[from..]
        .iter()
        .filter(|(name, fields)| name.contains(".record.") && fields["where"] == "window show")
        .map(|(name, fields)| format!("{name} {fields}"))
        .collect();
    assert!(
        records.is_empty(),
        "the show of a shown window recorded {records:?}"
    );
}
