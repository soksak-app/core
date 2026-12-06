//! The application menu of Linux: the menus of the language host library as the menu bar of the shared native library at the top
//! of the composition window of each window (menu_bar.h). GPUI keeps the menus of `set_menus` on Linux without showing them
//! (`LinuxPlatform::set_menus` of gpui-pre-linux 0.3.15 only stores them, and `get_menus` returns them), so the menu interface of
//! GPUI misses the requirement of the contract that the menu shows in each window and runs its items. The keys of the items are
//! accelerators of the composition window, which GTK runs while GTK holds the keyboard. GPUI holds the keyboard while the X input
//! focus lies on its focus proxy (V2 of docs/spec/hosts.md#gpuikit-decisions), where GTK receives no key, so the keys of the items
//! of the host are also key bindings of GPUI that run the same items (`bind_keys`, K2 menu bar on Linux).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit as gpui;
use serde_json::{Value, json};
use soksak_host::menu::{Menu, MenuItem};

use crate::menu::Modifier;

/// The receiver of the ids of the chosen items of the host.
type Selected = Rc<dyn Fn(&str)>;

thread_local! {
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
/// item, whose events go to the host. An edit item acts on the widget that holds the keyboard of GTK, so its key is no key
/// binding of GPUI.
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

/// Converts a key of the contract table into a GPUI keystroke, in which the command key is the control key of Linux, as in the
/// menu bar of the library.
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
pub fn set_menu(menus: Vec<Menu>, selected: impl Fn(&str) + 'static) -> Result<(), String> {
    let keys = item_keys(&menus)?;
    let menu = application_menu(menus)?;
    let selected: Selected = Rc::new(selected);
    soksak_host::platform::set_menu_bar(&menu.to_string(), Rc::clone(&selected))?;
    SELECTED.with(|installed| *installed.borrow_mut() = Some(selected));
    KEYS.with(|installed| *installed.borrow_mut() = keys);
    Ok(())
}

/// The menu of menus in the form of the menu bar of the library (menu_bar.h).
fn application_menu(menus: Vec<Menu>) -> Result<Value, String> {
    menus
        .into_iter()
        .map(|menu| {
            let items = menu
                .items
                .into_iter()
                .map(menu_item)
                .collect::<Result<Vec<_>, String>>()?;
            // default: the app menu of the contract table has no title, because its title is the application name.
            let title = menu.title.unwrap_or_else(|| NAME.to_string());
            Ok(json!({ "title": title, "items": items }))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Value::Array)
}

/// The menu of the contract table that holds the predefined item role, whose key the table gives.
fn role_menu(role: &str) -> Result<&'static str, String> {
    Ok(match role {
        "about" | "services" | "hide" | "hide-others" | "show-all" | "quit" => "app",
        "close-window" => "file",
        "undo" | "redo" | "cut" | "copy" | "paste" | "select-all" => "edit",
        "fullscreen" => "view",
        "bring-all-to-front" => "window",
        unknown => return Err(format!("the menu has unknown item {unknown:?}")),
    })
}

/// The title that an item of the role keeps when the contract table gives it none, as GTK applications title the item.
fn system_title(role: &str) -> Result<&'static str, String> {
    Ok(match role {
        "about" => "About",
        "services" => "Services",
        "hide" => "Hide",
        "hide-others" => "Hide Others",
        "show-all" => "Show All",
        "quit" => "Quit",
        "close-window" => "Close Window",
        "undo" => "Undo",
        "redo" => "Redo",
        "cut" => "Cut",
        "copy" => "Copy",
        "paste" => "Paste",
        "select-all" => "Select All",
        "fullscreen" => "Toggle Full Screen",
        "bring-all-to-front" => "Bring All to Front",
        unknown => return Err(format!("the menu has unknown item {unknown:?}")),
    })
}

/// One item of the menu model as an item of the menu bar of the library. The quit item is an item of the host, because the
/// predefined quit of a framework ends the application without the saves of the host quit (docs/spec/hosts.md, Quit request);
/// about shows the about dialog of GTK; the edit items run their command on the focus widget of the window; and a predefined item
/// that Linux has no action for (services, hide, hide-others, show-all, close-window, fullscreen, bring-all-to-front) is shown
/// insensitive with the key of the contract table.
fn menu_item(item: MenuItem) -> Result<Value, String> {
    Ok(match item {
        MenuItem::Separator => json!({ "separator": true }),
        MenuItem::Command { id, title, key } => {
            let mut item = json!({ "title": title, "id": id });
            if let Some(key) = key {
                item["key"] = json!(key);
            }
            item
        }
        MenuItem::Predefined {
            role,
            title,
            with_app_name,
        } => {
            let title = match title {
                Some(title) if with_app_name => format!("{NAME} {title}"),
                Some(title) => title,
                None => system_title(role)?.to_string(),
            };
            let key = soksak_host::menu::item_key(role_menu(role)?, role)?;
            let mut item = match role {
                "about" => json!({
                    "title": title,
                    "about": { "name": NAME, "version": env!("CARGO_PKG_VERSION") },
                }),
                "quit" => json!({ "title": title, "id": "quit" }),
                "undo" | "redo" | "cut" | "copy" | "paste" | "select-all" => {
                    json!({ "title": title, "edit": role })
                }
                _ => json!({ "title": title }),
            };
            if !key.is_empty() {
                item["key"] = json!(key);
            }
            item
        }
    })
}

#[cfg(test)]
#[path = "../../../tests/platform/linux/menu_test.rs"]
mod menu_test;
