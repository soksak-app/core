use serde_json::{Value, json};

use super::validate_manifest;

/// A valid view plugin whose only setting is the item given (docs/spec/settings.md#secret-settings).
fn manifest_with_item(item: Value) -> Value {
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

/// A secret Text item whose consumer is the plugin probe.
fn secret_item() -> Value {
    json!({"component": "Text", "key": "probe.token", "label": "Token", "kind": "secret", "consumer": "probe"})
}

// A Text item of kind secret with its consumer is accepted (docs/spec/settings.md#secret-settings).
// contract: manifest.secret-text.with-consumer-is-accepted
#[test]
fn secret_text_item_with_consumer_is_accepted() {
    assert!(validate_manifest(&manifest_with_item(secret_item())).is_ok());
}

// A secret item is refused for each field that the declaration does not take, or for a missing or invalid consumer.
// contract: manifest.secret-text.refuses-what-it-does-not-take
#[test]
fn secret_text_item_refuses_what_it_does_not_take() {
    let cases: [(&str, Value, &str); 5] = [
        (
            "no consumer",
            json!({"consumer": null}),
            "consumer is required",
        ),
        (
            "consumer not an id",
            json!({"consumer": "Not An Id"}),
            "consumer must be a plugin id",
        ),
        ("default", json!({"default": "x"}), "takes no default"),
        (
            "maxLength",
            json!({"maxLength": 9}),
            "unknown field maxLength",
        ),
        ("scope", json!({"scope": "global"}), "takes no scope"),
    ];
    for (name, patch, want) in cases {
        let mut item = secret_item();
        for (field, value) in patch.as_object().unwrap() {
            if value.is_null() {
                item.as_object_mut().unwrap().remove(field);
            } else {
                item[field] = value.clone();
            }
        }
        let err = validate_manifest(&manifest_with_item(item)).expect_err(name);
        assert!(
            err.to_string().contains(want),
            "{name}: refused by another reason: {err}"
        );
    }
}
