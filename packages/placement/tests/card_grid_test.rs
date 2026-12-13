//! The card grid by its cases: rects counted by hand, and random trees whose rects were read in Chrome (docs/spec/cases/placement).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use soksak_placement::answer_json;

/// Lengths of hand cases and of the library are equal within rounding.
const EXACT: f64 = 1e-6;

fn read(name: &str) -> Value {
    let path = format!(
        "{}/../../docs/spec/cases/placement/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_slice(&std::fs::read(&path).expect(&path)).expect(&path)
}

fn run(name: &str, mut input: Value) -> Value {
    input["run"] = json!(name);
    serde_json::from_slice(&answer_json(input.to_string().as_bytes())).expect("the answer is JSON")
}

/// The first difference of two JSON values, with numbers equal within near.
fn differs(actual: &Value, wanted: &Value, near: f64, path: &str) -> Option<String> {
    let off = || Some(format!("{path}: {actual} is not {wanted}"));
    match (actual, wanted) {
        (Value::Number(a), Value::Number(b)) => {
            if (a.as_f64()? - b.as_f64()?).abs() <= near {
                None
            } else {
                off()
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .find_map(|(i, (a, b))| differs(a, b, near, &format!("{path}[{i}]"))),
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => a
            .iter()
            .find_map(|(key, a)| differs(a, &b[key], near, &format!("{path}.{key}"))),
        _ if actual == wanted => None,
        _ => off(),
    }
}

/// The rects of the cards and the boxes of a plan by their ids.
fn rects(plan: &Value) -> Value {
    let mut all: BTreeMap<String, Value> = BTreeMap::new();
    for card in plan["cards"].as_array().expect("cards") {
        let rect = json!({"x": card["x"], "y": card["y"], "w": card["w"], "h": card["h"]});
        all.insert(card["id"].as_str().expect("id").into(), rect);
    }
    for (id, rect) in plan["boxes"].as_object().expect("boxes") {
        all.insert(id.clone(), rect.clone());
    }
    json!(all)
}

/// Runs every case of a file and names each one that differs.
fn hold(file: &str) {
    let given = read(file);
    let near = given["near"].as_f64().unwrap_or(EXACT);
    let cases = given["cases"].as_array().expect("cases");
    assert!(!cases.is_empty(), "{file} holds no case");
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let plan = run("sizes", case["input"].clone());
            let found = if plan.get("error").is_some() {
                Some(plan.to_string())
            } else {
                differs(
                    &plan["corridor"],
                    &case["corridor"],
                    EXACT,
                    "corridor",
                )
                .or_else(|| differs(&rects(&plan), &case["rects"], near, "rects"))
                .or_else(|| {
                    let wanted = case.get("lines")?;
                    let lines = run(
                        "lines",
                        json!({"plan": plan, "gap": case["input"]["gap"], "grab": case["grab"]}),
                    );
                    differs(&lines, wanted, EXACT, "lines")
                })
            };
            found.map(|found| format!("{}: {found}", case["name"]))
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} cases of {file} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

#[test]
fn card_grids_counted_by_hand_hold() {
    hold("card-grid.json");
}

#[test]
fn card_grids_read_in_chrome_hold() {
    hold("card-grid-chrome.json");
}

#[test]
fn a_card_grid_refuses_a_wrong_input() {
    let grid = |tree: Value, width: f64| json!({"tree": tree, "width": width, "height": 10, "gap": 1, "least": {"width": 1, "height": 1}, "heads": {}, "frames": "corridor"});
    let kids = |share: f64| json!({"cut": "x", "kids": [{"share": share, "node": {"card": "a"}}]});
    for (input, text) in [
        (
            grid(json!({"card": "a"}), -1.0),
            "placement: width is -1; use a finite number from zero",
        ),
        (
            grid(json!({"card": "a", "width": -2}), 10.0),
            "placement: a is -2; use a finite number from zero",
        ),
        (
            grid(kids(0.0), 10.0),
            "placement: a share is 0; use a finite number above zero",
        ),
        (
            grid(json!({"cut": "x", "kids": []}), 10.0),
            "placement: a cut holds no kid",
        ),
        (
            grid(json!({"tab": "a"}), 10.0),
            "placement: a node is no cut, box or card",
        ),
    ] {
        assert_eq!(run("sizes", input), json!({ "error": text }));
    }
}
