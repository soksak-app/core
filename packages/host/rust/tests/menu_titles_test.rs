//! The Japanese titles of the application menu (docs/spec/host-contract.md, the "Application menu" table).

use soksak_host::menu::{MenuItem, build};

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
