use serde_json::{Value, json};

use super::validate_manifest;

/// A valid view plugin whose settings page holds one Select item, and whose section takes the rules.
fn manifest_with_rules(rules: Value) -> Value {
    let item = json!({"component": "Select", "key": "probe.value", "label": "Value", "description": "Choose.",
        "default": "value0", "values": [{"value": "value0", "label": "Value 0"}, {"value": "value1", "label": "Value 1"}]});
    let page = json!({"id": "probe", "label": "Probe", "description": "Probe settings.",
        "sections": [{"id": "main", "label": "Main", "description": "Main section.", "items": [item], "rules": rules}]});
    let mut manifest = json!({
        "id": "probe",
        "maker": "acme",
        "name": "Probe",
        "description": "Sample.",
        "surface": {"composition": {"kind": "view", "page": "ui/page.html"}},
        "mark": "P",
        "icon": "<svg></svg>",
        "settings": [page]
    });
    manifest["maker"] = json!("soksak");
    manifest
}

// A section takes the optional rules of the spec: minBelowMax and inRange name the items of the section (docs/spec/settings.md#declarations).
// contract: manifest.section.takes-min-below-max-and-in-range
#[test]
fn section_takes_rules_that_name_min_below_max_and_in_range() {
    let rules = json!([
        {"rule": "minBelowMax", "min": "probe.low", "max": "probe.high"},
        {"rule": "inRange", "key": "probe.mid", "min": "probe.low", "max": "probe.high", "fix": true}
    ]);
    validate_manifest(&manifest_with_rules(rules)).unwrap();
}

// A section rule that names no known rule is refused by name, with its position (docs/spec/settings.md#declarations).
// contract: manifest.section.refuses-an-unknown-rule
#[test]
fn section_refuses_a_rule_that_names_no_known_rule() {
    let rules = json!([{"rule": "sum", "min": "probe.low", "max": "probe.high"}]);
    assert_eq!(
        validate_manifest(&manifest_with_rules(rules)).unwrap_err(),
        "plugin probe: plugin.json settings: page probe, section main, rule 0: rule must be minBelowMax or inRange"
    );
}
