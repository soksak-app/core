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
        }))
        .unwrap();
        let rects = match solve_drawn(&input) {
            Ok(rects) => rects,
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
