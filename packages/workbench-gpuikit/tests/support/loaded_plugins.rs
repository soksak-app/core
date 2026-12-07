//! The plugin state of a test host whose installed plugins are the plugins that the window of the test loaded, each enabled at
//! version 1.0.0, so the first comparison of the window finds no change of the installed plugins and starts no apply
//! ([applying a change](../../../../docs/spec/installation.md#applying-a-change)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{plugin_state::Release, shell::Model};

/// VERSION is the version of each plugin that the window loaded and the host lists as installed.
const VERSION: &str = "1.0.0";

/// release gives model the release of each of its loaded plugins, with the package `@test/plugin-<id>` and [VERSION].
pub fn release(model: &mut Model) {
    let ids: Vec<String> = model
        .plugins
        .iter()
        .map(|plugin| plugin.id.clone())
        .collect();
    for id in ids {
        model.releases.insert(
            id.clone(),
            Release {
                package: format!("@test/plugin-{id}"),
                version: VERSION.to_string(),
            },
        );
    }
}

/// answer returns the answer of the plugin state read name of a host without a registry and outdated sidecars whose installed plugins
/// are ids, each enabled at [VERSION], and None for another name.
pub fn answer(name: &str, ids: &[&str]) -> Option<Value> {
    match name {
        "pluginsState" => {
            let plugins: Map<String, Value> = ids
                .iter()
                .map(|id| {
                    (
                        id.to_string(),
                        json!({"version": VERSION, "path": format!("/plugins/{id}/{VERSION}"), "enabled": true, "sidecars": {}}),
                    )
                })
                .collect();
            Some(json!({
                "core": "1.0.0", "registry": null, "index": null, "folders": ids.len(), "firstRun": false, "starter": null,
                "held": [], "installed": {"format": 3, "plugins": plugins, "sidecars": {}},
            }))
        }
        "sidecarsOutdated" => Some(json!([])),
        _ => None,
    }
}
