use serde_json::json;

use super::{PENDING_QUIT, menu_quit_source, request_quit_source};

// contract: menu.application.quit-is-a-host-item
#[test]
fn the_quit_item_records_its_menu_source_before_the_quit() {
    request_quit_source(menu_quit_source(5));
    let pending = PENDING_QUIT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    let source = pending.expect("the Quit item left no source for the exit request");
    assert_eq!(source.get("source"), Some(&json!("menu")));
    assert_eq!(source.get("event_type"), Some(&json!(5)));
}

// contract: host.menu-quit.without-event-type-names-only-the-menu
#[test]
fn a_menu_quit_without_an_event_type_names_only_the_menu() {
    let source = menu_quit_source(-1);
    assert_eq!(source.get("source"), Some(&json!("menu")));
    assert!(!source.contains_key("event_type"));
}
