//! The shared cases of the order of two plugin names in the pages Installed and Browse (`docs/spec/cases/plugin-name-order.json`,
//! [plugins](../../../docs/spec/settings.md#plugins)), which the page and the mygo workbench run as well.

use serde_json::Value;
use soksak_workbench_gpuikit::settings_pages::compare_names;

#[test]
fn each_plugin_name_order_case_sorts_its_names() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/plugin-name-order.json"
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the shared cases"))
            .expect("the JSON of the cases");
    for each in file["cases"].as_array().expect("the cases") {
        let order: Vec<&str> = each["order"]
            .as_array()
            .expect("the order")
            .iter()
            .map(|name| name.as_str().expect("a name"))
            .collect();
        let mut names: Vec<&str> = order.iter().rev().copied().collect();
        names.sort_by(|a, b| compare_names(a, b));
        assert_eq!(names, order, "{}", each["name"]);
    }
}
