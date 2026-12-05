//! The Japanese titles of the application menu and the title of the new window item of the Dock menu
//! (docs/spec/host-contract.md, the "Application menu" table).

use soksak_host::menu::{MenuItem, build, dock_new_window_title};

// contract: menu.dock.new-window-title-is-the-table-title
#[test]
fn the_dock_new_window_title_is_the_table_title() {
    for (language, want) in [
        ("ko", "새 창"),
        ("en", "New Window"),
        ("ja", "新規ウインドウ"),
    ] {
        assert_eq!(
            dock_new_window_title(language).as_deref(),
            Ok(want),
            "the title of {language}"
        );
    }
    assert_eq!(
        dock_new_window_title("fr"),
        Err("the menu table has no language \"fr\"".to_string()),
        "a language outside the table"
    );
}

// contract: menu.application.japanese-titles
#[test]
fn the_japanese_application_menu_has_the_table_titles() {
    let menus = build("ja").expect("the application menu of ja is built");
    assert_eq!(menus[0].id, "app", "the first menu is the app menu");
    let titles: Vec<Option<String>> = menus[1..].iter().map(|menu| menu.title.clone()).collect();
    let want: Vec<Option<String>> = ["ファイル", "編集", "表示", "ウインドウ", "ヘルプ"]
        .iter()
        .map(|title| Some(title.to_string()))
        .collect();
    assert_eq!(titles, want, "top-level menus");
    let view = menus
        .iter()
        .find(|menu| menu.id == "view")
        .expect("the view menu is built");
    let view_titles: Vec<String> = view.items[..3]
        .iter()
        .map(|item| match item {
            MenuItem::Command { title, .. } => title.clone(),
            other => panic!("the first view item is not a titled command: {other:?}"),
        })
        .collect();
    assert_eq!(
        view_titles,
        ["文字を大きく", "文字を小さく", "文字の標準サイズ"],
        "View menu text items"
    );
}
