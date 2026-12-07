//! The system notifications of the Linux module (src/platform/linux/notifications.rs) against the session bus of the display
//! session.

use std::sync::{Arc, Mutex, PoisonError};

use super::gtk_window::wait_until;

// The start reports the state of the notifications as its first event, a second start is refused, and a text with a NUL byte is
// refused before the library is called.
// contract: platform.linux.notifications-report-their-state-at-the-start
pub fn the_start_of_the_notifications_reports_their_state() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let events: Arc<Mutex<Vec<String>>> = Arc::default();
    let held = Arc::clone(&events);
    platform.start_notifications(Box::new(move |event| {
        held.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event);
    }))?;
    let first = wait_until(|| {
        events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .first()
            .cloned()
    });
    if first != r#"{"type":"state","authorization":"authorized","error":null}"# {
        return Err(format!("the first event is {first}"));
    }
    match platform.start_notifications(Box::new(|_| {})) {
        Err(error) if error == "system notifications are already started" => {}
        other => return Err(format!("a second start answered {other:?}")),
    }
    match platform.post_notification("note", "a\0title", "body") {
        Err(error) if error == "notification title contains a NUL byte" => {}
        other => return Err(format!("a title with a NUL byte answered {other:?}")),
    }
    match platform.remove_notification("a\0note") {
        Err(error) if error == "notification identifier contains a NUL byte" => Ok(()),
        other => Err(format!("an identifier with a NUL byte answered {other:?}")),
    }
}
