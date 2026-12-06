//! The application menu of Linux: the menus of the language host library as a GtkMenuBar at the top of the GtkWindow of the
//! main web view of each window, built by muda, the menu library of tao and Tauri, as the Tauri framework adapter shows its
//! menu on Linux. GPUI keeps the menus of `set_menus` on Linux without showing them (`LinuxPlatform::set_menus` of
//! gpui-pre-linux 0.3.15 only stores them), and the keys of a window go to its web views, whose X windows GPUI does not read,
//! so the menu interface of GPUI gives Linux no visible menu. The keys of the items are accelerators of the GtkWindow, which
//! GTK runs while GTK holds the keyboard. GPUI holds the keyboard while the X input focus lies on its focus proxy (V2 of
//! docs/spec/hosts.md#gpuikit-decisions), where GTK receives no key, so the keys of the items of the host are also key bindings
//! of GPUI that run the same items (`bind_keys`, K2 menu bar on Linux).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit as gpui;
use gtk::glib::WeakRef;
use gtk::prelude::{BinExt as _, Cast as _, ObjectExt as _, WidgetExt as _};
use soksak_host::menu::{Menu, MenuItem};

use crate::menu::Modifier;

/// The receiver of the ids of the chosen items of the host.
type Selected = Arc<dyn Fn(&str) + Send + Sync>;

thread_local! {
    /// The installed menu, which every window of the host shows.
    static MENU: RefCell<Option<muda::Menu>> = const { RefCell::new(None) };
    /// The GtkWindows of the main web views of the host, which show the installed menu while they live.
    static WINDOWS: RefCell<Vec<WeakRef<gtk::Window>>> = const { RefCell::new(Vec::new()) };
    /// The receiver of the items of the installed menu, which the menu bar and the key bindings of GPUI call.
    static SELECTED: RefCell<Option<Selected>> = const { RefCell::new(None) };
    /// The item id of each GPUI keystroke of the installed menu, which `bind_keys` binds in GPUI.
    static KEYS: RefCell<BTreeMap<String, String>> = const { RefCell::new(BTreeMap::new()) };
}

/// The item of the host that a key of the installed menu runs in GPUI.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = soksak, no_json)]
pub struct MenuKey {
    id: String,
}

/// The item id of each GPUI keystroke that the keymap of a GPUI application binds to `MenuKey`. The first `bind_keys` of an
/// application sets it and registers the listener of `MenuKey`, so each application has one listener.
#[derive(Default)]
struct BoundKeys(BTreeMap<String, String>);

impl gpui::Global for BoundKeys {}

/// Binds the keys of the installed menu in the keymap of the GPUI application cx, so a key that GPUI receives runs its item as
/// the accelerator of the menu bar runs it. A key that the installed menu no longer holds is bound to `NoAction`, the binding
/// of GPUI that removes the earlier bindings of a keystroke, because the keymap of GPUI removes no single binding and holds the
/// bindings of the workbench beside those of the menu. The item runs in a task after the dispatch of the key, as the new window
/// item of the Dock menu does, because GPUI dispatches an action inside an update of the application and an item such as a new
/// window updates the application itself.
pub fn bind_keys(cx: &mut gpui::App) -> Result<(), String> {
    if !cx.has_global::<BoundKeys>() {
        cx.on_action(|key: &MenuKey, cx| {
            let id = key.id.clone();
            cx.spawn(async move |_cx| run_item(&id)).detach();
        });
        cx.set_global(BoundKeys::default());
    }
    let keys = KEYS.with(|keys| keys.borrow().clone());
    let mut bindings = Vec::new();
    {
        let bound = &cx.global::<BoundKeys>().0;
        for (keystroke, id) in &keys {
            if bound.get(keystroke) != Some(id) {
                bindings.push(key_binding(
                    keystroke,
                    Box::new(MenuKey { id: id.clone() }),
                    cx,
                )?);
            }
        }
        for keystroke in bound
            .keys()
            .filter(|keystroke| !keys.contains_key(*keystroke))
        {
            bindings.push(key_binding(keystroke, Box::new(gpui::NoAction), cx)?);
        }
    }
    cx.bind_keys(bindings);
    cx.set_global(BoundKeys(keys));
    Ok(())
}

/// The key binding of keystroke to action in cx, without a context, so it applies wherever the keyboard of the window lies.
fn key_binding(
    keystroke: &str,
    action: Box<dyn gpui::Action>,
    cx: &gpui::App,
) -> Result<gpui::KeyBinding, String> {
    gpui::KeyBinding::load(keystroke, action, None, false, None, cx)
        .map_err(|error| format!("menu key {keystroke:?}: {error}"))
}

/// Runs the item id of the installed menu.
fn run_item(id: &str) {
    match SELECTED.with(|selected| selected.borrow().clone()) {
        Some(selected) => selected(id),
        None => soksak_host::application_log::log_error(
            "menu",
            format!("the key of the item {id} ran while no menu is installed"),
        ),
    }
}

/// The GPUI keystroke of each key of the items of the host in menus and the id of its item: the command items and the quit
/// item, whose events go to the host. A predefined item of GTK acts on the widget that holds the keyboard of GTK, so its key
/// is no key binding of GPUI.
fn item_keys(menus: &[Menu]) -> Result<BTreeMap<String, String>, String> {
    let mut keys = BTreeMap::new();
    for item in menus.iter().flat_map(|menu| menu.items.iter()) {
        let (id, key) = match item {
            MenuItem::Command {
                id, key: Some(key), ..
            } => (*id, *key),
            MenuItem::Predefined { role: "quit", .. } => {
                ("quit", soksak_host::menu::item_key("app", "quit")?)
            }
            _ => continue,
        };
        let keystroke = keystroke(key)?;
        if let Some(other) = keys.insert(keystroke.clone(), id.to_string()) {
            return Err(format!(
                "the menu gives the key {key:?} to the items {other} and {id}"
            ));
        }
    }
    Ok(keys)
}

/// Converts a key of the contract table into a GPUI keystroke, in which the command key is the control key of Linux, as in
/// `accelerator`.
pub fn keystroke(key: &str) -> Result<String, String> {
    let (modifiers, key) = crate::menu::menu_key(key)?;
    let has = |wanted: &[Modifier]| modifiers.iter().any(|modifier| wanted.contains(modifier));
    let mut text = String::new();
    if has(&[Modifier::Command, Modifier::Control]) {
        text.push_str("ctrl-");
    }
    if has(&[Modifier::Option]) {
        text.push_str("alt-");
    }
    if has(&[Modifier::Shift]) {
        text.push_str("shift-");
    }
    text.push_str(&key.to_lowercase());
    Ok(text)
}

/// The name of the application, which titles the menu without a title and starts the titles of the items with the
/// application name, as on macOS.
const NAME: &str = "Soksak";

/// Builds the menu of menus, shows it in every window of the host in place of the menu that it showed, and passes the id of
/// each chosen item of the host to selected. The keys of its items take effect in GPUI at the next `bind_keys`.
pub fn set_menu(
    menus: Vec<Menu>,
    selected: impl Fn(&str) + Send + Sync + 'static,
) -> Result<(), String> {
    let keys = item_keys(&menus)?;
    let menu = application_menu(menus)?;
    let selected: Selected = Arc::new(selected);
    let chosen = Arc::clone(&selected);
    // The previous handler held the calls of the previous menu, which this menu replaces.
    drop(muda::MenuEvent::set_event_handler(Some(Arc::new(
        move |event: muda::MenuEvent| chosen(event.id().as_ref()),
    ))));
    SELECTED.with(|installed| *installed.borrow_mut() = Some(selected));
    KEYS.with(|installed| *installed.borrow_mut() = keys);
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

/// The muda menu of menus.
fn application_menu(menus: Vec<Menu>) -> Result<muda::Menu, String> {
    let menu = muda::Menu::new();
    for submenu in menus {
        let items = submenu
            .items
            .into_iter()
            .map(menu_item)
            .collect::<Result<Vec<_>, String>>()?;
        let items: Vec<&dyn muda::IsMenuItem> = items.iter().map(|item| &**item).collect();
        // default: the app menu of the contract table has no title, because its title is the application name.
        let title = submenu.title.unwrap_or_else(|| NAME.to_string());
        let built = muda::Submenu::with_id_and_items(submenu.id, title, true, &items)
            .map_err(|error| error.to_string())?;
        menu.append(&built).map_err(|error| error.to_string())?;
    }
    Ok(menu)
}

/// One item of the menu model as a muda item. A predefined item that GTK has no action for is shown disabled by muda.
fn menu_item(item: MenuItem) -> Result<Box<dyn muda::IsMenuItem>, String> {
    fn boxed<T: muda::IsMenuItem + 'static>(item: T) -> Box<dyn muda::IsMenuItem> {
        Box::new(item)
    }
    Ok(match item {
        MenuItem::Separator => boxed(muda::PredefinedMenuItem::separator()),
        MenuItem::Command { id, title, key } => {
            let accelerator = key.map(accelerator).transpose()?;
            boxed(muda::MenuItem::with_id(id, title, true, accelerator))
        }
        MenuItem::Predefined {
            role,
            title,
            with_app_name,
        } => {
            let title = title.map(|title| {
                if with_app_name {
                    format!("{NAME} {title}")
                } else {
                    title
                }
            });
            let title = title.as_deref();
            boxed(match role {
                "about" => muda::PredefinedMenuItem::about(
                    title,
                    Some(muda::AboutMetadata {
                        name: Some(NAME.to_string()),
                        version: Some(env!("CARGO_PKG_VERSION").to_string()),
                        ..Default::default()
                    }),
                ),
                "services" => muda::PredefinedMenuItem::services(title),
                "hide" => muda::PredefinedMenuItem::hide(title),
                "hide-others" => muda::PredefinedMenuItem::hide_others(title),
                "show-all" => muda::PredefinedMenuItem::show_all(title),
                // The predefined quit item of the framework ends the application without the saves of the host quit, so
                // Quit is an item of the host whose event runs the host quit (docs/spec/hosts.md, Quit request).
                "quit" => {
                    let key = accelerator(soksak_host::menu::item_key("app", "quit")?)?;
                    let title = title.ok_or("the quit item has no title")?;
                    return Ok(boxed(muda::MenuItem::with_id(
                        "quit",
                        title,
                        true,
                        Some(key),
                    )));
                }
                "close-window" => muda::PredefinedMenuItem::close_window(title),
                "undo" => muda::PredefinedMenuItem::undo(title),
                "redo" => muda::PredefinedMenuItem::redo(title),
                "cut" => muda::PredefinedMenuItem::cut(title),
                "copy" => muda::PredefinedMenuItem::copy(title),
                "paste" => muda::PredefinedMenuItem::paste(title),
                "select-all" => muda::PredefinedMenuItem::select_all(title),
                "fullscreen" => muda::PredefinedMenuItem::fullscreen(title),
                "bring-all-to-front" => muda::PredefinedMenuItem::bring_all_to_front(title),
                unknown => return Err(format!("the menu has unknown item {unknown:?}")),
            })
        }
    })
}

/// Converts a key of the contract table into a muda accelerator, in which the command key is the control key of Linux.
pub fn accelerator(key: &str) -> Result<muda::accelerator::Accelerator, String> {
    let (modifiers, key) = crate::menu::menu_key(key)?;
    let mut text: Vec<&str> = modifiers
        .into_iter()
        .map(|modifier| match modifier {
            Modifier::Command => "CmdOrCtrl",
            Modifier::Shift => "Shift",
            Modifier::Control => "Control",
            Modifier::Option => "Alt",
        })
        .collect();
    text.push(&key);
    let text = text.join("+");
    text.parse()
        .map_err(|error| format!("menu key {text:?}: {error}"))
}
