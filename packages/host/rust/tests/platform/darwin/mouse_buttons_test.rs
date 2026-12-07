//! The mouse button watch of the macOS module (src/platform/darwin/mouse_buttons.rs) against the AppKit event monitors that the
//! native library installs on the main thread.

use std::sync::{Arc, Mutex, PoisonError};

// The watch reports the mask of the held buttons once at its start, and the process holds one watch: a second watch is refused.
// The buttons that a person holds during the test are not the test's to choose, so the test reads the count of the reports, not the
// mask.
// contract: platform.darwin.mouse-button-watch-reports-the-mask-at-its-start
pub fn the_button_watch_reports_the_held_buttons_at_its_start() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let masks: Arc<Mutex<Vec<u64>>> = Arc::default();
    let held = Arc::clone(&masks);
    platform.watch_buttons(Box::new(move |mask| {
        held.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(mask);
    }))?;
    let got = masks.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if got.len() != 1 {
        return Err(format!(
            "the start of the watch reported the masks {got:?}, want one mask"
        ));
    }
    match platform.watch_buttons(Box::new(|_| {})) {
        Err(error) if error == "the mouse buttons are already watched" => Ok(()),
        other => Err(format!("a second watch answered {other:?}")),
    }
}
