//! Tests of the contract table of the application menu.
//!
//! The menu builder decides the titles and the order from the "Application menu" table of docs/spec/host-contract.md.
//! Here the titles by language, the order and the shortcut format of the table are checked. The window check layer
//! compares the built menu bar itself with host.menu.

use soksak_host::menu;
use soksak_host_tauriv2::accelerator;

/// The list of the titles of the top-level menus by language.
fn menu_titles(language: &str) -> Vec<String> {
    menu::MENUS
        .iter()
        .map(|(id, _, _, _)| menu::menu_title(id, language).unwrap())
        .collect()
}

/// The titles, in table order, of the menu items whose title is in the table (source "title").
fn titled_item_titles(menu_id: &str, language: &str) -> Vec<String> {
    menu::ITEMS
        .iter()
        .filter(|(row, _, source, ..)| *row == menu_id && *source == "title")
        .map(|(_, id, _, _, _, _, _)| menu::item_title(menu_id, id, language).unwrap())
        .collect()
}

// The table rows that the system places by itself when the application finishes starting. The builder does not build them.
// close-all is provided by the system. The system does not provide fullscreen (measured, V5-112), so the
// builder builds it.
const OS_INSERTED: [&str; 1] = ["close-all"];

/// Returns the item ids of a menu in table order.
fn item_ids(menu_id: &str) -> Vec<&'static str> {
    menu::ITEMS
        .iter()
        .filter(|(row, id, ..)| *row == menu_id && !OS_INSERTED.contains(id))
        .map(|(_, id, ..)| *id)
        .collect()
}

// contract: menu.application.view-has-full-screen-and-text-size
#[test]
fn view_menu_has_full_screen_and_text_size() {
    // The builder items of the view menu are the three text sizes and full screen. The system does not provide full
    // screen (measured), so the builder builds it (V5-112).
    assert_eq!(
        item_ids("view"),
        ["text-larger", "text-smaller", "text-default", "fullscreen"]
    );
    // A text size item uses the page command id as the menu item id.
    assert!(menu::runs_page_command("core.text.larger"));
    assert!(menu::runs_page_command("core.text.smaller"));
    assert!(menu::runs_page_command("core.text.reset"));
    assert!(!menu::runs_page_command("new-window"));
    // The shortcuts are converted from the key format of the contract table to the format of the menu library. The text
    // sizes are =, - and 0.
    assert_eq!(accelerator("cmd+=").unwrap(), "CmdOrCtrl+=");
    assert_eq!(accelerator("cmd+-").unwrap(), "CmdOrCtrl+-");
    assert_eq!(accelerator("cmd+0").unwrap(), "CmdOrCtrl+0");
    assert_eq!(accelerator("shift+cmd+n").unwrap(), "Shift+CmdOrCtrl+n");
    assert_eq!(accelerator("ctrl+cmd+f").unwrap(), "Control+CmdOrCtrl+f");
    assert_eq!(accelerator("opt+cmd+w").unwrap(), "Option+CmdOrCtrl+w");
    // close-all is provided by the system, so the key cell of the table is empty.
    assert!(accelerator("cmd+").is_err());
    assert!(accelerator("meta+w").is_err());
}

// contract: menu.application.view-has-full-screen-and-text-size, menu.application.edit-undo-and-redo-are-framework-items
#[test]
fn table_titles_serve_both_languages() {
    // The title of the app menu is the application name, so the table leaves it empty.
    assert_eq!(
        menu_titles("ko"),
        ["", "파일", "편집", "보기", "윈도우", "도움말"]
    );
    assert_eq!(
        menu_titles("en"),
        ["", "File", "Edit", "View", "Window", "Help"]
    );
    // The item titles and the order also follow the table. For the file, edit and view menus, all items that have a
    // title are compared.
    assert_eq!(titled_item_titles("file", "ko"), ["윈도우 닫기"]);
    assert_eq!(titled_item_titles("file", "en"), ["Close Window"]);
    // Undo and redo are system items: the table gives them no title, so the framework provides their title and their
    // shortcut, because AppKit sets the title of an item with the undo: or redo: action from the undo manager when it
    // validates the menu (docs/spec/host-contract.md#application-menu).
    for id in ["undo", "redo"] {
        assert!(
            menu::ITEMS
                .iter()
                .any(|(row, item, source, ko, en, _, _)| *row == "edit"
                    && *item == id
                    && *source == "system"
                    && ko.is_empty()
                    && en.is_empty()),
            "{id} is not a system item without a title in the edit menu"
        );
    }
    assert_eq!(
        titled_item_titles("edit", "ko"),
        ["잘라내기", "복사", "붙여넣기", "모두 선택"]
    );
    assert_eq!(
        titled_item_titles("view", "ko"),
        ["글자 크게", "글자 작게", "글자 기본 크기"]
    );
    assert_eq!(
        titled_item_titles("edit", "en"),
        ["Cut", "Copy", "Paste", "Select All"]
    );
    assert_eq!(
        titled_item_titles("view", "en"),
        ["Bigger Text", "Smaller Text", "Default Text Size"]
    );
    assert_eq!(titled_item_titles("window", "ko"), ["새 창"]);
    // The placement order of the items is the table order. The app menu is the order in which show_all was added to the
    // predefined items of the default tauri menu.
    assert_eq!(
        item_ids("app"),
        [
            "about",
            "settings",
            "services",
            "hide",
            "hide-others",
            "show-all",
            "quit"
        ]
    );
    assert_eq!(item_ids("file"), ["close-window"]);
    assert_eq!(
        item_ids("view"),
        ["text-larger", "text-smaller", "text-default", "fullscreen"]
    );
    assert_eq!(item_ids("window"), ["new-window", "bring-all-to-front"]);
    assert_eq!(item_ids("help"), ["debug"]);
    // A language that is not in the contract table cannot build a menu.
    let error = menu::menu_title("file", "fr").unwrap_err();
    assert!(error.contains("fr"), "{error}");
    // Japanese is a language of the table: its titles come from the ja column, and a system item has no title in it.
    assert_eq!(menu::menu_title("file", "ja").unwrap(), "ファイル");
    assert_eq!(menu::item_title("app", "settings", "ja").unwrap(), "設定…");
    assert!(menu::item_title("edit", "undo", "ja").unwrap().is_empty());
    assert!(menu::language_column("korean").is_err());
}

// contract: menu.application.help-has-debug
#[test]
fn help_menu_has_debug() {
    assert_eq!(item_ids("help"), ["debug"]);
    assert_eq!(titled_item_titles("help", "ko"), ["디버그"]);
    assert_eq!(titled_item_titles("help", "en"), ["Debug"]);
    assert_eq!(menu::page_command("debug"), Some("core.debug.open"));
    assert_eq!(menu::page_command("text-larger"), Some("core.text.larger"));
    assert_eq!(menu::page_command("new-window"), None);
}

// contract: menu.application.app-has-settings
#[test]
fn app_menu_has_settings() {
    assert_eq!(item_ids("app")[1], "settings");
    assert_eq!(menu::item_title("app", "settings", "ko").unwrap(), "설정…");
    assert_eq!(
        menu::item_title("app", "settings", "en").unwrap(),
        "Settings…"
    );
    assert_eq!(menu::page_command("settings"), Some("core.settings.open"));
    assert_eq!(accelerator("cmd+,").unwrap(), "CmdOrCtrl+,");
}
