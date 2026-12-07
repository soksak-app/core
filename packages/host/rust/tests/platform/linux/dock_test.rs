//! The application menu and the main window of the Linux module (src/platform/linux/dock.rs) against the native library and real
//! GTK windows on the X server. packages/native/tests/platform/linux/application_menu_test.c checks the menu bar itself.

use std::ffi::c_char;

use super::gtk_window::TestWindow;

unsafe extern "C" {
    /// The entry of the callback table of the library that delivers the deep link callback to the installed table of the host.
    fn sp_host_callback_deep_link_opened(address: *mut c_char);
}

// The shown window is the main window of the application, and its menu is empty without a menu bar; a selection in a window
// without a menu bar and a selection without a window answer the reason of the library, and an application without a shown window
// has no main window.
// contract: platform.linux.menu-and-main-window-go-through-the-library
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

/// The title of the new window action that the test passes, as the host passes the title of its menu table.
const NEW_WINDOW: &str = "Open a Window";

// The launcher actions are the Dock menu of Linux: the installation writes the desktop entry of the identifier in the data folder of
// the test (XDG_DATA_HOME, which linux_test sets before GTK starts), the items are the titles of its actions, whose new window action
// has the title that the caller passes, and the selection of the
// new window item runs the new window function through the session bus of the display session; a title without an action is refused.
// The deep link callback of the library passes each address to the deep link function of the installation, in the order of the
// callbacks (docs/spec/hosts.md#linux-deep-links); packages/native/tests/platform/linux/launcher_test.c checks that the Open calls
// of the session bus deliver that callback.
// contract: platform.linux.launcher-actions-and-deep-links-go-through-the-library
pub fn the_launcher_actions_hold_the_new_window_item_and_run_it() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    let opened = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = opened.clone();
    let received = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let sink = received.clone();
    if platform.install_dock_menu(
        "app.soksak.platform-test",
        "Open\0",
        Box::new(|| {}),
        Box::new(|_| {}),
    ) != Err("new window title contains a NUL byte".to_string())
    {
        return Err("a title with a NUL byte is not refused before the library".into());
    }
    platform.install_dock_menu(
        "app.soksak.platform-test",
        NEW_WINDOW,
        Box::new(move || count.set(count.get() + 1)),
        Box::new(move |address| sink.borrow_mut().push(address)),
    )?;
    let addresses = [
        c"soksak://core/open?path=%2Ftmp&name=a+b",
        c"soksak://plugin.example/run",
    ];
    for address in addresses {
        // SAFETY: the library lends the text to the handler for the call, which copies it; the text outlives the call.
        unsafe { sp_host_callback_deep_link_opened(address.as_ptr().cast_mut()) };
    }
    let expected: Vec<String> = addresses
        .iter()
        .map(|address| address.to_string_lossy().into_owned())
        .collect();
    if *received.borrow() != expected {
        return Err(format!(
            "the deep link function received {:?}, expected {expected:?}",
            received.borrow()
        ));
    }
    let items = platform.dock_items()?;
    if items != serde_json::json!([NEW_WINDOW]) {
        return Err(format!("the launcher actions are {items}"));
    }
    let data = std::env::var_os("XDG_DATA_HOME").ok_or("XDG_DATA_HOME is not set")?;
    let entry = std::path::Path::new(&data).join("applications/app.soksak.platform-test.desktop");
    let text =
        std::fs::read_to_string(&entry).map_err(|error| format!("{}: {error}", entry.display()))?;
    if !text.contains("DBusActivatable=true\n") || !text.contains("Actions=new-window;\n") {
        return Err(format!("the desktop entry {} is\n{text}", entry.display()));
    }
    platform.dock_select(NEW_WINDOW)?;
    super::gtk_window::wait_until(|| (opened.get() == 1).then_some(()));
    match platform.dock_select("Missing") {
        Err(error) if error == "Dock menu has no item \"Missing\"" => Ok(()),
        other => Err(format!("a title without an action answered {other:?}")),
    }
}
