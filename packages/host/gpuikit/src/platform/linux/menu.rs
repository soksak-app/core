//! The application menu of Linux: the menus of the language host library as a GtkMenuBar at the top of the GtkWindow of the
//! main web view of each window, built by muda, the menu library of tao and Tauri (`menu_bar.rs`), as the Tauri framework
//! adapter shows its menu on Linux. GPUI keeps the menus of `set_menus` on Linux without showing them (`LinuxPlatform::set_menus` of
//! gpui-pre-linux 0.3.15 only stores them), and the keys of a window go to its web views, whose X windows GPUI does not read,
//! so the menu interface of GPUI gives Linux neither a visible menu nor its keys. The keys of the items are accelerators of
//! the GtkWindow, which GTK runs before the focused web view receives the key.

use std::cell::RefCell;

use gtk::glib::WeakRef;
use gtk::prelude::{BinExt as _, Cast as _, ObjectExt as _, WidgetExt as _};
use soksak_host::menu::Menu;

use crate::platform::menu_bar;

thread_local! {
    /// The installed menu, which every window of the host shows.
    static MENU: RefCell<Option<muda::Menu>> = const { RefCell::new(None) };
    /// The GtkWindows of the main web views of the host, which show the installed menu while they live.
    static WINDOWS: RefCell<Vec<WeakRef<gtk::Window>>> = const { RefCell::new(Vec::new()) };
}

/// Builds the menu of menus, shows it in every window of the host in place of the menu that it showed, and passes the id of
/// each chosen item of the host to selected.
pub fn set_menu(
    menus: Vec<Menu>,
    selected: impl Fn(&str) + Send + Sync + 'static,
) -> Result<(), String> {
    let menu = menu_bar::application_menu(menus)?;
    menu_bar::handle_selection(selected);
    let previous = MENU.with(|installed| installed.borrow_mut().take());
    for window in windows() {
        if let Some(previous) = &previous {
            previous
                .remove_for_gtk_window(&window)
                .map_err(|error| format!("the previous menu stays in a window: {error}"))?;
        }
        show(&menu, &window)?;
    }
    MENU.with(|installed| *installed.borrow_mut() = Some(menu));
    Ok(())
}

/// Shows the installed menu in window, the GtkWindow of a new main web view, and in that window after each later
/// `set_menu`.
pub fn add_window(window: &gtk::Window) -> Result<(), String> {
    WINDOWS.with(|windows| windows.borrow_mut().push(window.downgrade()));
    MENU.with(|installed| match installed.borrow().as_ref() {
        Some(menu) => show(menu, window),
        None => Ok(()),
    })
}

/// Removes window, the GtkWindow of a main web view that closes, from the windows of the menu and removes the menu bar from
/// it. wry keeps the GtkWindow of a closed child web view without destroying it, so the window leaves the list here and
/// not by its end.
pub fn remove_window(window: &gtk::Window) -> Result<(), String> {
    let listed = WINDOWS.with(|windows| {
        let mut windows = windows.borrow_mut();
        let listed = windows
            .iter()
            .any(|held| held.upgrade().as_ref() == Some(window));
        windows.retain(|held| held.upgrade().is_some_and(|held| held != *window));
        listed
    });
    if !listed {
        return Ok(());
    }
    MENU.with(|installed| match installed.borrow().as_ref() {
        Some(menu) => menu
            .remove_for_gtk_window(window)
            .map_err(|error| format!("the menu stays in a closed window: {error}")),
        None => Ok(()),
    })
}

/// The live windows of the host; a closed window leaves the list.
fn windows() -> Vec<gtk::Window> {
    WINDOWS.with(|windows| {
        let mut windows = windows.borrow_mut();
        windows.retain(|window| window.upgrade().is_some());
        windows.iter().filter_map(WeakRef::upgrade).collect()
    })
}

/// Puts the menu bar of menu at the top of the box that wry places in the GtkWindow above its web view.
fn show(menu: &muda::Menu, window: &gtk::Window) -> Result<(), String> {
    let container = window
        .child()
        .ok_or("the window of the main web view holds no box")?
        .downcast::<gtk::Box>()
        .map_err(|child| {
            format!(
                "the window of the main web view holds a {}, not a box",
                child.type_().name()
            )
        })?;
    menu.init_for_gtk_window(window, Some(&container))
        .map_err(|error| format!("the menu is not shown in the window: {error}"))?;
    // GTK lays out no window whose GdkWindow it does not own, and wry lays out the GtkWindow of a child web view only when it
    // places the web view (`set_bounds` in `src/webkitgtk/mod.rs` allocates the window its size), so the window lays out its
    // box again in its present size, which places the menu bar above the web view.
    window.size_allocate(&window.allocation());
    Ok(())
}
