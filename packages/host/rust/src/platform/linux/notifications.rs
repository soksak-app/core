//! The system notifications of the native library (host_api_notifications.h). The events of the notifications arrive through the
//! host callback notification_event.

use std::ffi::{CStr, CString, c_char};
use std::sync::OnceLock;

unsafe extern "C" {
    fn startNotifications() -> *const c_char;
    fn main_sp_notifications_post(
        identifier: *const c_char,
        title: *const c_char,
        body: *const c_char,
    );
    fn main_sp_notifications_remove(identifier: *const c_char);
}

/// The function that receives the events of the notifications. The library holds one notification source per process, so only
/// one is kept.
static RECEIVER: OnceLock<Box<dyn Fn(String) + Send + Sync>> = OnceLock::new();

/// The callback notification_event: gives the event to the receiver of start, which the library starts before it reports.
pub extern "C" fn received(_context: usize, json: *mut c_char) {
    // SAFETY: the library passes a NUL-terminated text that it holds during the call.
    let event = unsafe { CStr::from_ptr(json) }
        .to_string_lossy()
        .into_owned();
    match RECEIVER.get() {
        Some(receive) => receive(event),
        None => {
            eprintln!(
                "native callback notification_event arrived before the notifications started: {event}"
            );
            std::process::abort()
        }
    }
}

fn text(field: &str, value: &str) -> Result<CString, String> {
    CString::new(value).map_err(|_| format!("notification {field} contains a NUL byte"))
}

/// Starts to use the system notifications. Call it on the main thread.
pub fn start(receive: Box<dyn Fn(String) + Send + Sync>) -> Result<(), String> {
    RECEIVER
        .set(receive)
        .map_err(|_| "system notifications are already started".to_string())?;
    // SAFETY: the function takes no arguments and answers NULL or a static text.
    let failure = unsafe { startNotifications() };
    if failure.is_null() {
        Ok(())
    } else {
        // SAFETY: the library answers a static NUL-terminated text.
        Err(unsafe { CStr::from_ptr(failure) }
            .to_string_lossy()
            .into_owned())
    }
}

/// Posts or replaces the notification of identifier. Call it on the main thread.
pub fn post(identifier: &str, title: &str, body: &str) -> Result<(), String> {
    let (identifier, title, body) = (
        text("identifier", identifier)?,
        text("title", title)?,
        text("body", body)?,
    );
    // SAFETY: the three texts live during the call, which copies them.
    unsafe { main_sp_notifications_post(identifier.as_ptr(), title.as_ptr(), body.as_ptr()) };
    Ok(())
}

/// Clears the notification of identifier. Call it on the main thread.
pub fn remove(identifier: &str) -> Result<(), String> {
    let identifier = text("identifier", identifier)?;
    // SAFETY: the text lives during the call, which copies it.
    unsafe { main_sp_notifications_remove(identifier.as_ptr()) };
    Ok(())
}
