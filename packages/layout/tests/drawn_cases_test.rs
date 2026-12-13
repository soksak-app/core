//! The layout engine on the drawn tree of a host against its shared cases (docs/spec/cases/spec-layout-drawn.json, F2183): the kinds
//! table places each drawn node and gives its rect by its path exactly. The same crate built for wasm32 runs the same cases on the page
//! and in mygo.

use serde_json::Value;
use soksak_layout::{DrawnInput, solve_drawn};

const CASES: &str = include_str!("../../../docs/spec/cases/spec-layout-drawn.json");

#[test]
fn the_layout_engine_places_the_drawn_tree_of_each_case() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let mut failures = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let input: DrawnInput = serde_json::from_value(serde_json::json!({
            "drawn": case["drawn"], "seat": case["seat"], "lengths": file["lengths"], "measure": case["measure"],
            // default: a case of no heights gives none.
            "heights": case.get("heights").cloned().unwrap_or(serde_json::json!({})),
        }))
        .unwrap();
        let rects = match solve_drawn(&input) {
            Ok(answer) => {
                // A case that names the leaves the engine asks for wants those alone.
                if let Some(want) = case.get("ask")
                    && serde_json::json!(answer.ask)
                        != serde_json::json!(
                            serde_json::from_value::<std::collections::BTreeMap<String, f32>>(
                                want.clone()
                            )
                            .unwrap()
                        )
                {
                    failures.push(format!("{name}: asks {:?}, want {want}", answer.ask));
                }
                answer.rects
            }
            Err(error) => {
                failures.push(format!("{name}: {error}"));
                continue;
            }
        };
        for (path, want) in case["rects"].as_object().unwrap() {
            let Some(rect) = rects.get(path) else {
                failures.push(format!("{name}: {path} is not placed"));
                continue;
            };
            for (key, value) in want.as_object().unwrap() {
                let got = match key.as_str() {
                    "x" => rect.x,
                    "y" => rect.y,
                    "w" => rect.w,
                    "h" => rect.h,
                    "content" => rect.content,
                    other => panic!("no rect key {other}"),
                };
                if got != value.as_f64().unwrap() as f32 {
                    failures.push(format!("{name}: {path} {key} = {got}, want {value}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The lengths of the cases hold each token that the table names, and the engine places a node of every kind with each of its modifiers.
#[test]
fn the_layout_engine_places_every_kind_with_the_lengths_of_its_table() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let table: Value = serde_json::from_str(soksak_layout::kinds_json()).unwrap();
    let mut failures = Vec::new();
    for token in table["tokens"].as_array().unwrap() {
        if file["lengths"].get(token.as_str().unwrap()).is_none() {
            failures.push(format!("the cases give no length {token}"));
        }
    }
    for (name, kind) in table["kinds"].as_object().unwrap() {
        let mut props = vec![serde_json::json!({})];
        for modifier in kind["modifiers"].as_array().unwrap() {
            let prop = modifier["prop"].as_str().unwrap();
            // default: a modifier of no value holds for a prop that is true.
            let value = modifier.get("value").cloned().unwrap_or(true.into());
            props.push(serde_json::json!({ prop: value }));
        }
        for props in props {
            let input: DrawnInput = serde_json::from_value(serde_json::json!({
                "drawn": [{ "kind": name, "path": "0", "props": props }], "seat": { "w": 400, "h": 300 }, "lengths": file["lengths"], "measure": { "0": [20, 16] },
            }))
            .unwrap();
            if let Err(error) = solve_drawn(&input) {
                failures.push(format!("{name} {props}: {error}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A height that a component takes as a length parameter is the length of that prop of the node.
#[test]
fn the_layout_engine_reads_a_height_of_a_length_parameter_from_its_prop() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let input: DrawnInput = serde_json::from_value(serde_json::json!({
        "drawn": [{ "kind": "cardStatus", "path": "0", "props": { "height": 22 } }], "seat": { "w": 400, "h": 300 }, "lengths": file["lengths"],
    }))
    .unwrap();
    let rect = solve_drawn(&input).unwrap().rects["0"];
    assert_eq!([rect.x, rect.y, rect.w, rect.h], [0., 0., 400., 22.]);
}
