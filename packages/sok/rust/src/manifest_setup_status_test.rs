use serde_json::{Value, json};

use super::validate_manifest;

/// A valid view plugin with one settings page whose only item is a SetupStatus over the commands probe.add, probe.rename and
/// probe.remove, which its exposes declares.
fn setup_status_manifest() -> Value {
    json!({
        "id": "probe",
        "maker": "acme",
        "name": "Probe",
        "description": "Sample.",
        "surface": {"composition": {"kind": "view", "page": "ui/page.html"}},
        "mark": "P",
        "icon": "<svg></svg>",
        "exposes": {"commands": [
            {"name": "probe.add", "description": "Adds.", "params": {"type": "object"}, "result": {"type": "null"}},
            {"name": "probe.rename", "description": "Renames.", "params": {"type": "object"}, "result": {"type": "null"}},
            {"name": "probe.remove", "description": "Removes.", "params": {"type": "object"}, "result": {"type": "null"}}
        ]},
        "settings": [{"id": "agents", "label": "Agents", "description": "Sample.",
            "sections": [{"id": "main", "label": "Main", "items": [
                {"component": "SetupStatus", "label": "Setup", "source": "probe.setup", "commands": ["probe.add", "probe.rename", "probe.remove"]}
            ]}]}]
    })
}

// A plugin page that holds a SetupStatus is refused as a core status, whatever its commands, because a plugin item reads only its own
// statuses (docs/spec/settings.md#declarations).
// contract: manifest.setup-status.refused-on-a-plugin-page
#[test]
fn setup_status_on_a_plugin_page_is_refused_as_a_core_status() {
    let error = validate_manifest(&setup_status_manifest()).unwrap_err();
    assert_eq!(
        error,
        "plugin probe: plugin.json settings: page agents, section main, item 0: component SetupStatus reads a core status and is not allowed on a plugin page",
        "error = {error}"
    );
}
