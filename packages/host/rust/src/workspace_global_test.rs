use serde_json::json;

use super::global_keys_of;

// An item with scope global is a global key without a list naming it, and a declaration with the list settings.global is refused
// with an error that names workbench.json (docs/spec/settings.md#values).
// contract: workspace.settings.global-keys-are-the-declared-list
#[test]
fn the_global_keys_are_the_items_with_scope_global() {
    let pages = json!([{"id": "probe", "sections": [{"id": "main", "items": [
        {"component": "Toggle", "key": "probe", "scope": "global"},
        {"component": "Toggle", "key": "local"}
    ]}]}]);
    assert_eq!(
        global_keys_of(&json!({"settings": {}, "settingsPages": pages})),
        Ok(vec!["probe".to_string()])
    );
    assert_eq!(
        global_keys_of(&json!({"settings": {"global": ["probe"]}, "settingsPages": pages})),
        Err("workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages".to_string())
    );
}
