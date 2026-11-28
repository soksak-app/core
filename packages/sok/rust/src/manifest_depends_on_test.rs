use serde_json::{Value, json};

use super::validate_manifest;

/// A valid view plugin whose page holds a Toggle and a Number whose dependsOn is the value given.
fn manifest_with_depends_on(depends_on: Value) -> Value {
    let items = json!([
        {"component": "Toggle", "key": "probe.saver", "label": "Saver", "default": true},
        {"component": "Number", "key": "probe.delay", "label": "Delay", "default": 5, "min": 1, "max": 60, "dependsOn": depends_on}
    ]);
    let page = json!({"id": "probe", "label": "Probe", "description": "Probe settings.",
        "sections": [{"id": "main", "label": "Main", "description": "Main section.", "items": items}]});
    json!({
        "id": "probe",
        "maker": "soksak",
        "name": "Probe",
        "description": "Sample.",
        "surface": {"composition": {"kind": "view", "page": "ui/page.html"}},
        "mark": "P",
        "icon": "<svg></svg>",
        "settings": [page]
    })
}

// contract: plugins.setting.depends-on-names-a-toggle
// An item dependsOn is the key of a Toggle of the same page; any other dependsOn is refused with the page, the section and the item
// (docs/spec/settings.md#declarations).
#[test]
fn depends_on_names_the_key_of_a_toggle_of_the_page() {
    validate_manifest(&manifest_with_depends_on(json!("probe.saver"))).unwrap();
    for depends_on in [
        json!({"key": "probe.saver", "value": true}),
        json!("probe.missing"),
        json!("probe.delay"),
    ] {
        assert_eq!(
            validate_manifest(&manifest_with_depends_on(depends_on.clone())).unwrap_err(),
            "plugin probe: plugin.json settings: page probe, section main, item 1: dependsOn must name the key of a Toggle of the page",
            "{depends_on}"
        );
    }
}
