use serde_json::{Value, json};

use super::validate_manifest;

/// A valid view plugin whose settings page holds one item of the component with count values.
fn values_manifest(component: &str, count: usize) -> Value {
    let values: Vec<Value> = (0..count)
        .map(|i| json!({"value": format!("value{i}"), "label": format!("Value {i}")}))
        .collect();
    let item = json!({"component": component, "key": "probe.value", "label": "Value", "description": "Choose.", "default": "value0", "values": values});
    let page = json!({"id": "probe", "label": "Probe", "description": "Probe settings.",
        "sections": [{"id": "main", "label": "Main", "description": "Main section.", "items": [item]}]});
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

// contract: plugins.setting.select-takes-two-or-more-values
// A Select takes two or more values and a Segmented takes two or three, as the spec states (docs/spec/settings.md#declarations).
#[test]
fn select_takes_two_or_more_values_and_segmented_two_or_three() {
    for count in [2, 3] {
        assert!(
            validate_manifest(&values_manifest("Select", count)).is_ok(),
            "a Select of {count} values is refused"
        );
    }
    assert_eq!(
        validate_manifest(&values_manifest("Select", 1)).expect_err("a Select of 1 value"),
        "plugin probe: plugin.json settings: page probe, section main, item 0: component Select takes 2 or more values"
    );
    assert!(validate_manifest(&values_manifest("Segmented", 3)).is_ok());
    assert_eq!(
        validate_manifest(&values_manifest("Segmented", 4)).expect_err("a Segmented of 4 values"),
        "plugin probe: plugin.json settings: page probe, section main, item 0: component Segmented takes 2 or 3 values"
    );
}
