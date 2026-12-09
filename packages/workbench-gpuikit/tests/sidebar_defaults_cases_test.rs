//! The shared cases of the effective default sidebar sets and links (`docs/spec/cases/sidebar-defaults.json`,
//! [default sidebar sets](../../../docs/spec/plugins.md#default-sidebar-sets)) run against the model of the gpuikit workbench: the
//! sidebars of the environment declaration stand beside the defaults of the loaded plugins, each replacing only the default of the
//! same id or the same `{place, plugin}`.

use serde_json::{Value, json};
use soksak_workbench_gpuikit::shell::Model;

// contract: sidebar.defaults.cases-give-the-effective-lists
#[test]
fn each_shared_sidebar_defaults_case_gives_its_effective_lists() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/sidebar-defaults.json"
    ))
    .expect("sidebar-defaults.json");
    let file: Value = serde_json::from_str(&text).expect("sidebar-defaults.json is JSON");
    let plugins = file["plugins"].as_array().expect("plugins is a list");
    let mut failures = Vec::new();
    for case in file["cases"].as_array().expect("cases is a list") {
        let mut environment =
            json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
        if let Some(sidebars) = case.get("sidebars") {
            environment["sidebars"] = sidebars.clone();
        }
        let name = &case["name"];
        match Model::declared("main", &environment, plugins) {
            Err(error) => failures.push(format!("{name}: {error}")),
            Ok(model) => {
                let (sets, links) = (model.applied("sets").0, model.applied("links").0);
                if sets != case["sets"] || links != case["links"] {
                    failures.push(format!(
                        "{name}: the effective lists are {sets} and {links}, not {} and {}",
                        case["sets"], case["links"]
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
