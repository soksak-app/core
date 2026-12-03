//! The window facts, the on-screen state and the window numbers of the Linux module (src/platform/linux/window.rs) against real
//! GTK windows on the X server.

use super::gtk_window::TestWindow;

#[cfg(feature = "diagnostics")]
/// The framework window of a real GtkWindow, as the framework adapter gives it to the host.
fn framework_window(window: &TestWindow) -> soksak_host::framework::Window {
    use soksak_host::framework::AppHandle;
    use soksak_host_test_support::test_framework::{Fixture, FixtureFrontend};
    use std::sync::Arc;

    let app = AppHandle::new(Arc::new(Fixture::default()));
    app.window_of(Arc::new(FixtureFrontend::with_native(window.window, Ok(0))))
}

// The facts of a window are read in two parts: the GTK facts on the main thread and the stacking order from the X server after
// the main-thread step. A window that GTK has not realized has no facts, and a read that is dropped unfinished releases its facts.
pub fn the_facts_of_a_window_are_read_in_two_parts() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let read = platform.window_facts_begin(window.window)?;
    let facts = platform.window_facts_finish(read)?;
    if !facts.is_object() || facts.get("order").is_none() {
        return Err(format!("the facts hold no order of the window: {facts}"));
    }
    let dropped = platform.window_facts_begin(window.window)?;
    drop(dropped);
    let unrealized = TestWindow::new(40, 40);
    match platform.window_facts_begin(unrealized.window) {
        Err(error) if error.starts_with("window state: ") => Ok(()),
        Err(error) => Err(format!(
            "the facts of an unrealized window failed with {error:?}"
        )),
        Ok(_) => Err("the facts of an unrealized window were read".into()),
    }
}

// A window is on screen while the X server shows it, and not after it was hidden.
pub fn a_window_is_on_screen_while_it_is_shown() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    if !platform.window_on_screen(window.window)? {
        return Err("a shown window is not on screen".into());
    }
    window.hide();
    if platform.window_on_screen(window.window)? {
        return Err("a hidden window is on screen".into());
    }
    match platform.window_on_screen(0) {
        Err(error) => (error == "window on screen: the window is gone")
            .then_some(())
            .ok_or(format!("the window 0 failed with {error:?}")),
        Ok(on_screen) => Err(format!("the window 0 answered {on_screen}")),
    }
}

// The window numbers are the X window of the window first and then the X windows of its transient windows; a window without an X
// window has none, which is an error.
#[cfg(feature = "diagnostics")]
pub fn the_window_numbers_name_the_window_and_its_transient_windows() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let dialog = TestWindow::new(80, 80);
    dialog.transient_for(&window);
    dialog.show();
    let numbers = platform.window_numbers(&framework_window(&window))?;
    if numbers != vec![window.number(), dialog.number()] {
        return Err(format!(
            "the numbers {numbers:?} are not the window {} and its dialog {}",
            window.number(),
            dialog.number()
        ));
    }
    let unrealized = TestWindow::new(40, 40);
    match platform.window_numbers(&framework_window(&unrealized)) {
        Err(error) if error.starts_with("window numbers: ") => Ok(()),
        other => Err(format!("an unrealized window answered {other:?}")),
    }
}
