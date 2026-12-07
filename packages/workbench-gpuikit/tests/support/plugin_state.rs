//! The plugin state of a test host without plugins, which a window reads when it opens
//! ([plugin state and commands](../../../../docs/spec/installation.md#plugin-state-and-commands)).

use serde_json::{Value, json};

/// answer returns the answer of the plugin state read name of a host without a registry, plugins and outdated sidecars, and None for
/// another name.
pub fn answer(name: &str) -> Option<Value> {
    match name {
        "pluginsState" => Some(json!({
            "core": "1.0.0", "registry": null, "index": null, "folders": 0, "firstRun": false, "starter": null, "held": [],
            "installed": {"format": 3, "plugins": {}, "sidecars": {}},
        })),
        "sidecarsOutdated" => Some(json!([])),
        _ => None,
    }
}
