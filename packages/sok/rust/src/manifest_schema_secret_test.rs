use serde_json::{Value, json};

use super::validate_manifest;

/// A valid view plugin whose command probe.add takes the parameter token, which its schema marks secret with the value given.
fn schema_secret_manifest(secret: Value) -> Value {
    json!({
        "id": "probe",
        "maker": "acme",
        "name": "Probe",
        "description": "Sample.",
        "surface": {"composition": {"kind": "view", "page": "ui/page.html"}},
        "mark": "P",
        "icon": "<svg></svg>",
        "exposes": {"commands": [
            {"name": "probe.add", "description": "Adds.", "params": {"type": "object", "properties": {
                "token": {"type": "array", "secret": secret, "items": {"type": "string"}}
            }}, "result": {"type": "null"}}
        ]}
    })
}

// A schema takes the keyword secret with a boolean, as the reader of the plugin API does (docs/spec/exposure.md#entry-fields), and
// refuses another value.
// contract: manifest.schema.takes-secret
#[test]
fn a_schema_takes_secret() {
    if let Err(error) = validate_manifest(&schema_secret_manifest(json!(true))) {
        panic!("a schema with secret true is refused: {error}");
    }
    let error = validate_manifest(&schema_secret_manifest(json!("yes"))).unwrap_err();
    assert_eq!(
        error, "probe exposes probe.add params.token: secret must be a boolean",
        "error = {error}"
    );
}
