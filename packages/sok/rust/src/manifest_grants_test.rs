use serde_json::{Value, json};

use super::validate_manifest;

/// A valid view plugin that depends on the sidecar probe-files and declares the global folder setting assets. Its grants member
/// is set when grants is given (docs/spec/sidecars.md#folder-grant).
fn grants_manifest(grants: Option<Value>) -> Value {
    let mut manifest = json!({
        "id": "probe",
        "maker": "soksak",
        "name": "Probe",
        "description": "Sample.",
        "surface": {"composition": {"kind": "view", "page": "ui/page.html"}},
        "mark": "P",
        "icon": "<svg></svg>",
        "dependencies": {"@scope/probe-files": "^0.0.14"},
        "settings": [{
            "id": "probe",
            "label": "Probe",
            "description": "Probe settings.",
            "sections": [{
                "id": "main",
                "label": "Main",
                "description": "Main section.",
                "items": [{
                    "component": "Folder",
                    "key": "assets",
                    "label": "Assets",
                    "command": "choose-assets",
                    "default": "~/Projects",
                    "scope": "global"
                }]
            }]
        }]
    });
    if let Some(grants) = grants {
        manifest["grants"] = grants;
    }
    manifest
}

// A plugin without grants is accepted, and so is a grant that names a dependency and a global folder setting.
// contract: manifest.grant.names-a-dependency-and-a-global-folder
#[test]
fn a_grant_naming_a_dependency_and_a_global_folder_is_accepted() {
    let plain = validate_manifest(&grants_manifest(None));
    assert!(
        plain.is_ok(),
        "a plugin without grants is refused: {plain:?}"
    );
    let grant = json!({"sidecar": "@scope/probe-files", "setting": "assets"});
    let granted = validate_manifest(&grants_manifest(Some(json!([grant]))));
    assert!(granted.is_ok(), "a valid grant is refused: {granted:?}");
}

// A grants member that is malformed or names an unknown member, a sidecar that is not a dependency, a setting that is not a
// global folder, or a repeated pair is refused with the reason that plugin-api gives.
// contract: manifest.grant.refusals-name-the-reason
#[test]
fn grant_refusals_name_the_reason() {
    let grant = json!({"sidecar": "@scope/probe-files", "setting": "assets"});
    let cases = [
        (json!({}), "plugin probe: grants must be an array"),
        (json!(["assets"]), "plugin probe: grant must be an object"),
        (
            json!([{"sidecar": "@scope/probe-files", "setting": "assets", "operations": ["list"]}]),
            "plugin probe grant: unknown field operations",
        ),
        (
            json!([{"sidecar": "@scope/other", "setting": "assets"}]),
            "plugin probe: grant sidecar @scope/other is not a dependency",
        ),
        (
            json!([{"sidecar": "@scope/probe-files", "setting": "missing"}]),
            "plugin probe: grant setting missing is not a global folder setting",
        ),
        (
            json!([grant.clone(), grant]),
            "plugin probe: grant @scope/probe-files assets is repeated",
        ),
    ];
    for (grants, want) in cases {
        let error = validate_manifest(&grants_manifest(Some(grants))).unwrap_err();
        assert_eq!(error, want, "error = {error}");
    }
}

// A manifest with a grant error and a settings item error reports the grant error first, as plugin-api does: plugin-api checks the
// grants before the items of the settings declaration.
// contract: manifest.grant.error-comes-before-a-settings-item-error
#[test]
fn a_grant_error_comes_before_a_settings_item_error() {
    let grant = json!({"sidecar": "@scope/other", "setting": "assets"});
    let mut manifest = grants_manifest(Some(json!([grant])));
    manifest["settings"][0]["sections"][0]["items"][0]
        .as_object_mut()
        .unwrap()
        .remove("command");
    let error = validate_manifest(&manifest).unwrap_err();
    assert_eq!(
        error, "plugin probe: grant sidecar @scope/other is not a dependency",
        "error = {error}"
    );
}
