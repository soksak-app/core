//! The gpuikit replay of the shared cases of the workbench regions (docs/spec/cases/regions, F2190): the renderer of gpuikit resolves the
//! region tree of docs/spec/regions against the state of the case, and the layout engine gives each drawn node the rect of the case
//! exactly. The case gives the boxes of the leaves, so the test compares the tree and the placement and no font.

use std::{collections::BTreeMap, path::Path};

use serde_json::{Value, json};
use soksak_layout::{DrawnInput, kinds_json, solve_drawn};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;
use soksak_workbench_gpuikit::spec_surface::{SpecDrawn, SpecSurface};

fn read(path: &Path) -> Value {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The drawn nodes as the engine takes them, a kind that is a leaf of the engine without its children; items gets the row key of each
/// drawn node by its path.
fn engine_nodes(
    kinds: &Value,
    nodes: &[SpecDrawn],
    items: &mut BTreeMap<String, String>,
) -> Vec<Value> {
    nodes
        .iter()
        .map(|node| {
            let holder = kinds[&node.kind]["holder"]
                .as_bool()
                .unwrap_or_else(|| panic!("the engine has no kind {}", node.kind));
            items.insert(node.path.clone(), node.item.clone());
            let children = engine_nodes(kinds, &node.children, items);
            json!({
                "kind": node.kind, "path": node.path, "props": node.props,
                "children": if holder { children } else { Vec::new() },
            })
        })
        .collect()
}

#[test]
fn each_region_case_stands_at_its_rects() {
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/spec");
    let kinds = serde_json::from_str::<Value>(kinds_json()).unwrap()["kinds"].clone();
    let mut ran = 0;
    for entry in std::fs::read_dir(spec.join("cases/regions")).unwrap() {
        let file = read(&entry.unwrap().path());
        let region = file["region"].as_str().unwrap();
        let tree = read(&spec.join(format!("regions/{region}.json"))).to_string();
        for each in file["cases"].as_array().unwrap() {
            let name = format!("{region}: {}", each["name"]);
            let mut surface = SpecSurface::new("core", region, &tree, DEFAULT_UI_CAPS).unwrap();
            let state =
                json!({"surface": region, "revision": 1, "state": each["state"], "lists": {}});
            let refused = name.clone();
            surface.offer(
                "ui.state",
                state,
                Box::new(move |reply| {
                    if let Err(error) = reply {
                        panic!("{refused}: {error}");
                    }
                }),
            );
            surface.frame();
            let mut items = BTreeMap::new();
            let drawn = engine_nodes(&kinds, &surface.tree(), &mut items);
            assert_eq!(surface.problems(), Vec::<String>::new(), "{name}");
            let input: DrawnInput = serde_json::from_value(json!({
                "drawn": drawn, "seat": each["seat"], "lengths": file["lengths"], "measure": each["measure"],
                "heights": each["heights"],
            }))
            .unwrap();
            let answer = solve_drawn(&input).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(
                answer.ask.is_empty(),
                "{name}: the case gives no height of {:?}",
                answer.ask
            );
            for (path, want) in each["rects"].as_object().unwrap() {
                let got = answer
                    .rects
                    .get(path)
                    .unwrap_or_else(|| panic!("{name}: {path} has no rect"));
                let want = ["x", "y", "w", "h"].map(|key| want[key].as_f64().unwrap() as f32);
                assert_eq!([got.x, got.y, got.w, got.h], want, "{name}: {path}");
            }
            for (path, want) in each["items"].as_object().unwrap() {
                assert_eq!(
                    items.get(path).map(String::as_str),
                    want.as_str(),
                    "{name}: {path}"
                );
            }
            ran += 1;
        }
    }
    assert!(ran > 0, "docs/spec/cases/regions holds no case");
}
