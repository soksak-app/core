//! Tests of the application menu of Linux as the menu bar of the shared native library and the key bindings of GPUI.

use serde_json::json;
use soksak_host::menu::{Menu, MenuItem};

use super::{application_menu, item_keys, keystroke};

/// The application menu without a title and an edit menu, with an item of each kind.
fn menus() -> Vec<Menu> {
    vec![
        Menu {
            id: "app",
            title: None,
            items: vec![
                MenuItem::Predefined {
                    role: "about",
                    title: Some("About".to_string()),
                    with_app_name: true,
                },
                MenuItem::Separator,
                MenuItem::Predefined {
                    role: "quit",
                    title: None,
                    with_app_name: false,
                },
            ],
        },
        Menu {
            id: "edit",
            title: Some("Edit".to_string()),
            items: vec![
                MenuItem::Predefined {
                    role: "copy",
                    title: None,
                    with_app_name: false,
                },
                MenuItem::Predefined {
                    role: "hide",
                    title: None,
                    with_app_name: false,
                },
                MenuItem::Command {
                    id: "core.palette.open",
                    title: "Command Palette".to_string(),
                    key: Some("cmd+shift+p"),
                },
                MenuItem::Command {
                    id: "core.view.reload",
                    title: "Reload".to_string(),
                    key: None,
                },
            ],
        },
    ]
}

// The command key of the contract table is the control key of Linux, and the option key is alt.
// contract: gpuikit.linux.menu-is-the-menu-bar-of-the-library
#[test]
fn a_key_of_the_contract_table_is_a_gpui_keystroke_with_the_control_key() {
    assert_eq!(keystroke("cmd+q"), Ok("ctrl-q".to_string()));
    assert_eq!(keystroke("cmd+shift+P"), Ok("ctrl-shift-p".to_string()));
    assert_eq!(keystroke("ctrl+opt+x"), Ok("ctrl-alt-x".to_string()));
    assert_eq!(
        keystroke("cmd+meta+x"),
        Err("menu key \"cmd+meta+x\" has unknown modifier \"meta\"".to_string())
    );
}

// The menu bar names the application menu after the application, gives the about item the about dialog of GTK, the quit item to
// the host, the edit items to the focus widget, and an item without a Linux action only its title and its key.
// contract: gpuikit.linux.menu-is-the-menu-bar-of-the-library
#[test]
fn the_menus_are_the_menu_bar_of_the_native_library() {
    assert_eq!(
        application_menu(menus()),
        Ok(json!([
            {
                "title": "Soksak",
                "items": [
                    {
                        "title": "Soksak About",
                        "about": { "name": "Soksak", "version": env!("CARGO_PKG_VERSION") },
                    },
                    { "separator": true },
                    { "title": "Quit", "id": "quit", "key": "cmd+q" },
                ],
            },
            {
                "title": "Edit",
                "items": [
                    { "title": "Copy", "edit": "copy", "key": "cmd+c" },
                    { "title": "Hide", "key": "cmd+h" },
                    { "title": "Command Palette", "id": "core.palette.open", "key": "cmd+shift+p" },
                    { "title": "Reload", "id": "core.view.reload" },
                ],
            },
        ]))
    );
}

// Only the items whose events go to the host bind a key in GPUI: the command items with a key and the quit item.
// contract: gpuikit.linux.menu-is-the-menu-bar-of-the-library
#[test]
fn the_keys_of_the_items_of_the_host_are_gpui_keystrokes() {
    let keys = item_keys(&menus()).expect("the keys of the menus are distinct");
    assert_eq!(
        keys.into_iter().collect::<Vec<_>>(),
        [
            ("ctrl-q".to_string(), "quit".to_string()),
            ("ctrl-shift-p".to_string(), "core.palette.open".to_string()),
        ]
    );
}

// Two items with one key and an unknown predefined item are refused, so no menu runs an item that the person did not choose.
// contract: gpuikit.linux.menu-is-the-menu-bar-of-the-library
#[test]
fn a_key_of_two_items_and_an_unknown_item_are_refused() {
    let twice = vec![Menu {
        id: "file",
        title: Some("File".to_string()),
        items: vec![
            MenuItem::Command {
                id: "core.project.open",
                title: "Open".to_string(),
                key: Some("cmd+o"),
            },
            MenuItem::Command {
                id: "core.project.other",
                title: "Other".to_string(),
                key: Some("cmd+o"),
            },
        ],
    }];
    assert_eq!(
        item_keys(&twice),
        Err("the menu gives the key \"cmd+o\" to the items core.project.open and core.project.other".to_string())
    );
    let unknown = vec![Menu {
        id: "app",
        title: None,
        items: vec![MenuItem::Predefined {
            role: "print",
            title: None,
            with_app_name: false,
        }],
    }];
    assert_eq!(
        application_menu(unknown),
        Err("the menu has unknown item \"print\"".to_string())
    );
}
