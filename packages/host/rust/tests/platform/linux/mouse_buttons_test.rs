//! The mouse button watch of the Linux module (src/platform/linux/mouse_buttons.rs) against the raw button events of XInput2 on the
//! X server of the test.

use std::sync::{Arc, Mutex, PoisonError};

// The watch reports the mask of the held buttons at its start, which is empty while no button of the X server is held, and the
// process holds one watch: a second watch is refused.
// contract: platform.linux.mouse-button-watch-reports-the-mask-at-its-start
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
    if got != [0] {
        return Err(format!(
            "the start of the watch reported the masks {got:?}, want one empty mask"
        ));
    }
    match platform.watch_buttons(Box::new(|_| {})) {
        Err(error) if error == "the mouse buttons are already watched" => Ok(()),
        other => Err(format!("a second watch answered {other:?}")),
    }
}
