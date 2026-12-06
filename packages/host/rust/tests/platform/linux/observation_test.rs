//! The observations of a window of the Linux module (src/platform/linux/observation.rs) against the native library and a real GTK
//! window on the X server.

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use soksak_host::platform::{Handle, Platform};

use super::gtk_window::{TestWindow, wait_until};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: *mut c_void) -> *mut c_void;
    fn gtk_widget_set_can_focus(widget: *mut c_void, can: i32);
    fn gtk_window_set_focus(window: *mut c_void, focus: *mut c_void);
}

/// The start of an observation of a window.
type Start = fn(&dyn Platform, Handle, Box<dyn Fn()>) -> Result<Handle, String>;
/// The end of an observation of a window.
type End = fn(&dyn Platform, Handle);

// Each observation of a window starts and ends, a widget that is no window is refused with the name of the observation, and the
// first responder observation calls its function when a widget of the window takes the focus.
// contract: platform.linux.window-observations-start-and-report
pub fn the_observations_of_a_window_start_and_report() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let toplevel = window.window as *mut c_void;
    // SAFETY: GTK runs on this thread; the child of the test window is its GtkFixed, a widget that is no window.
    let fixed = unsafe { gtk_bin_get_child(toplevel) };
    let kinds: [(&str, Start, End); 3] = [
        (
            "first responder",
            |platform, window, changed| platform.observe_responder(window, changed),
            |platform, observation| platform.end_responder_observation(observation),
        ),
        (
            "cursor",
            |platform, window, changed| platform.observe_cursor(window, changed),
            |platform, observation| platform.end_cursor_observation(observation),
        ),
        (
            "sheet",
            |platform, window, changed| platform.observe_sheet(window, changed),
            |platform, observation| platform.end_sheet_observation(observation),
        ),
    ];
    for (name, start, end) in kinds {
        match start(platform, fixed as Handle, Box::new(|| {})) {
            Err(error) if error == format!("the {name} of the window cannot be observed") => {}
            other => {
                return Err(format!(
                    "the {name} observation of a widget that is no window answered {other:?}"
                ));
            }
        }
        let observation = start(platform, window.window, Box::new(|| {}))?;
        end(platform, observation);
    }
    let changed = Rc::new(Cell::new(false));
    let heard = Rc::clone(&changed);
    let observation =
        platform.observe_responder(window.window, Box::new(move || heard.set(true)))?;
    // SAFETY: GTK runs on this thread, and the widget is a child of the window.
    unsafe {
        gtk_widget_set_can_focus(fixed, 1);
        gtk_window_set_focus(toplevel, fixed);
    }
    wait_until(|| changed.get().then_some(()));
    platform.end_responder_observation(observation);
    Ok(())
}
