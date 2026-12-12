//! The layout engine against the shared cases of spec surface layout (docs/spec/cases/spec-layout-solver.json, F2183): each case gives
//! its rects exactly. The same crate built for wasm32 runs the same cases on the page and in mygo, and must give the same bits.

use std::collections::BTreeMap;

use serde_json::Value;
use soksak_layout::{Input, solve};

const CASES: &str = include_str!("../../../docs/spec/cases/spec-layout-solver.json");

#[test]
fn the_layout_engine_gives_the_rects_of_each_solver_case() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let mut failures = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let measure: BTreeMap<String, [f32; 2]> = case["measure"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(id, size)| {
                (
                    id.clone(),
                    [
                        size["w"].as_f64().unwrap() as f32,
                        size["h"].as_f64().unwrap() as f32,
                    ],
                )
            })
            .collect();
        let input = Input {
            tree: serde_json::from_value(case["tree"].clone()).unwrap(),
            seat: serde_json::from_value(case["seat"].clone()).unwrap(),
            measure,
        };
        let rects = match solve(&input) {
            Ok(rects) => rects,
            Err(error) => {
                failures.push(format!("{name}: {error}"));
                continue;
            }
        };
        for (id, want) in case["rects"].as_object().unwrap() {
            let Some(rect) = rects.get(id) else {
                failures.push(format!("{name}: {id} is not placed"));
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
                    failures.push(format!("{name}: {id} {key} = {got}, want {value}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
