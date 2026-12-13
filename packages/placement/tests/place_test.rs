//! The place of a menu by its cases (docs/spec/cases/placement): boxes counted by hand and the boxes that Floating UI 1.8.0 gives random
//! menus.

use serde_json::{Value, json};
use soksak_placement::answer_json;

/// Numbers are equal within rounding.
const EXACT: f64 = 1e-9;

fn read(name: &str) -> Value {
    let path = format!(
        "{}/../../docs/spec/cases/placement/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_slice(&std::fs::read(&path).expect(&path)).expect(&path)
}

fn place(mut input: Value) -> Value {
    input["run"] = json!("place");
    serde_json::from_slice(&answer_json(input.to_string().as_bytes())).expect("the answer is JSON")
}

fn same(actual: &Value, wanted: &Value) -> bool {
    ["x", "y", "w", "h"].iter().all(|key| {
        let number = |box_: &Value| box_[key].as_f64();
        matches!((number(actual), number(wanted)), (Some(a), Some(b)) if (a - b).abs() <= EXACT)
    })
}

#[test]
fn each_menu_stands_at_the_box_counted_by_hand() {
    let cases = read("place.json");
    let cases = cases["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 13);
    for case in cases {
        let actual = place(case["input"].clone());
        assert!(
            same(&actual, &case["box"]),
            "{}: {actual} is not {}",
            case["name"],
            case["box"]
        );
    }
}

#[test]
fn each_random_menu_stands_where_floating_ui_puts_it() {
    let record = read("place-floating.json");
    let rows = record["rows"].as_array().expect("rows");
    assert_eq!(Some(rows.len() as u64), record["count"].as_u64());
    let mut different = Vec::new();
    for row in rows {
        let actual = place(json!({
            "anchor": { "x": row[0], "y": row[1], "w": row[2], "h": row[3] },
            "size": { "w": row[4], "h": row[5] },
            "window": { "w": row[6], "h": row[7] },
            "align": row[8],
            "gap": row[9],
            "inside": row[10],
        }));
        if !same(
            &actual,
            &json!({ "x": row[11], "y": row[12], "w": row[13], "h": row[14] }),
        ) {
            different.push(format!("{row}: {actual}"));
        }
    }
    assert!(
        different.is_empty(),
        "{} of {} rows differ, the first: {}",
        different.len(),
        rows.len(),
        different[0]
    );
}

#[test]
fn a_window_without_room_gives_an_empty_box_inside_it() {
    let actual = place(json!({
        "anchor": { "x": 0, "y": 0, "w": 3, "h": 3 }, "size": { "w": 200, "h": 100 }, "window": { "w": 3, "h": 3 },
        "align": "start", "gap": 6, "inside": 2
    }));
    assert_eq!(
        (actual["w"].as_f64(), actual["h"].as_f64()),
        (Some(0.0), Some(0.0))
    );
}

#[test]
fn an_input_that_the_rule_does_not_take_is_refused() {
    let input = json!({
        "anchor": { "x": 0, "y": 0, "w": 10, "h": 10 }, "size": { "w": 200, "h": 100 }, "window": { "w": 800, "h": 600 },
        "align": "start", "gap": 6, "inside": 2
    });
    for (key, value, text) in [
        ("align", json!("middle"), "unknown variant `middle`"),
        ("size", json!({ "w": -1, "h": 100 }), "size.w is below 0"),
        (
            "window",
            json!({ "w": 800, "h": -600 }),
            "window.h is below 0",
        ),
        ("inside", json!(-2), "inside is below 0"),
        ("gap", Value::Null, "invalid type: null"),
        ("side", json!("top"), "unknown field `side`"),
    ] {
        let mut wrong = input.clone();
        wrong[key] = value;
        let answer = place(wrong);
        let error = answer["error"].as_str().unwrap_or_default();
        assert!(error.contains(text), "{key}: {answer}");
    }
}
