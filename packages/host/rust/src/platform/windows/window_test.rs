use super::*;

// contract: platform.windows.window.resize-animation-needs-no-process-setting
#[test]
fn the_instant_resize_changes_nothing_for_the_process() {
    assert_eq!(instant_window_resize(), Ok(()));
}
