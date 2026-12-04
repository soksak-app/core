//! The application menu as a menu of muda, the menu library of tao and Tauri, which the Linux and the Windows implementations
//! show as the menu bar of their windows. GPUI keeps the menus of `set_menus` on both systems without showing them, so the
//! menu interface of GPUI gives them neither a visible menu nor its keys, and both systems build the menu of the host library
//! here, the same menu that the Tauri framework adapter builds through the menu of Tauri, which is muda.

use soksak_host::framework::AppHandle;
use soksak_host::menu::{Menu, MenuItem};

use crate::menu::Modifier;

/// The name of the application, which titles the menu without a title and starts the titles of the items with the
/// application name, as on macOS.
const NAME: &str = "Soksak";

/// The handler of the chosen items of the host in app: Quit runs the host quit, and every other item runs its menu event.
pub fn host_items(app: &AppHandle) -> impl Fn(&str) + Send + Sync + 'static {
    let app = app.clone();
    move |id| {
        if id == "quit" {
            app.quit();
        } else {
            soksak_host::menu_event(&app, id);
        }
    }
}

/// Passes the id of each chosen item of the host to selected, in place of the handler of the previous menu.
pub fn handle_selection(selected: impl Fn(&str) + Send + Sync + 'static) {
    // The previous handler held the calls of the previous menu, which the new menu replaces.
    drop(muda::MenuEvent::set_event_handler(Some(
        std::sync::Arc::new(move |event: muda::MenuEvent| selected(event.id().as_ref())),
    )));
}

/// The muda menu of menus.
pub fn application_menu(menus: Vec<Menu>) -> Result<muda::Menu, String> {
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

/// One item of the menu model as a muda item. A predefined item that the system has no action for is shown disabled by muda.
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

/// Converts a key of the contract table into a muda accelerator, in which the command key is the control key of Linux and
/// Windows.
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
