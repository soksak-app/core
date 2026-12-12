//! The gpuikit solver of the places of a spec surface against its shared cases (docs/spec/cases/spec-layout-solver.json, F2183): each
//! case gives its rects exactly, as the page and mygo solvers give them.

use serde_json::Value;
use soksak_workbench_gpuikit::spec_layout::{SpecLayoutNode, solve_spec_layout};

const CASES: &str = include_str!("../../../docs/spec/cases/spec-layout-solver.json");

#[test]
fn the_spec_layout_solver_gives_the_rects_of_each_case() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let mut failures = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let tree: SpecLayoutNode = serde_json::from_value(case["tree"].clone()).unwrap();
        let measure = case["measure"].clone();
        let rects = solve_spec_layout(
            &tree,
            case["seat"]["w"].as_f64().unwrap(),
            case["seat"]["h"].as_f64().unwrap(),
            &move |node, _| {
                let size = &measure[node.id.as_str()];
                (size["w"].as_f64().unwrap(), size["h"].as_f64().unwrap())
            },
        );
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
                if got != value.as_f64().unwrap() {
                    failures.push(format!("{name}: {id} {key} = {got}, want {value}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
