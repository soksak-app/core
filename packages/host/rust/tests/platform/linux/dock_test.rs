//! The application menu and the main window of the Linux module (src/platform/linux/dock.rs) against the native library and real
//! GTK windows on the X server. packages/native/tests/platform/linux/application_menu_test.c checks the menu bar itself.

use super::gtk_window::TestWindow;

// The shown window is the main window of the application, and its menu is empty without a menu bar; a selection in a window
// without a menu bar and a selection without a window answer the reason of the library, and an application without a shown window
// has no main window.
pub fn the_main_window_and_its_menu_are_read_through_the_library() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let window = TestWindow::shown(40, 40);
    let main = platform.main_window()?;
    if main != window.window {
        return Err(format!(
            "the main window is {main}, not the shown window {}",
            window.window
        ));
    }
    let menu = platform.menu_items()?;
    if menu != serde_json::json!([]) {
        return Err(format!("a window without a menu bar has the menu {menu}"));
    }
    let expected = format!(
        "window {} application menu \"View\" item \"Zoom In\": the window has no menu bar",
        window.window
    );
    match platform.menu_select(window.window, "View", "Zoom In") {
        Err(error) if error == expected => {}
        other => return Err(format!("a window without a menu bar answered {other:?}")),
    }
    match platform.menu_select(0, "View", "Zoom In") {
        Err(error)
            if error
                == "window 0 application menu \"View\" item \"Zoom In\": menu action window is missing" =>
            {}
        other => return Err(format!("a selection without a window answered {other:?}")),
    }
    match platform.menu_select(window.window, "View\0", "Zoom In") {
        Err(error) if error.starts_with("menu title: ") => {}
        other => return Err(format!("a menu title with a NUL byte answered {other:?}")),
    }
    drop(window);
    match platform.main_window()? {
        0 => Ok(()),
        other => Err(format!(
            "an application without a shown window has the main window {other}"
        )),
    }
}
