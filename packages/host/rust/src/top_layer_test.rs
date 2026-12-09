//! The top layer of a window ([top layer](../../../../docs/spec/native-surfaces.md#top-layer)), by the cases of
//! `docs/spec/cases/top-layer.json` that the Go host reads too.

use super::{State, TopLayerItem, check, hit};
use crate::surfaces::Rect;
use serde_json::Value;

/// The file of the shared cases.
fn cases() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/top-layer.json"
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("top-layer.json is readable"))
            .expect("top-layer.json is JSON");
    for list in ["checks", "hits", "lifecycles"] {
        assert!(
            !file[list].as_array().expect("a list of cases").is_empty(),
            "the cases hold no {list}"
        );
    }
    file
}

/// The items of a case.
fn items(value: &Value) -> Vec<TopLayerItem> {
    serde_json::from_value(value.clone()).expect("the items of a case")
}

// The items of each check case are accepted or refused with the text of the case.
// contract: surfaces.top-layer.items-are-checked-before-layout
#[test]
fn the_top_layer_checks() {
    let mut failures = Vec::new();
    for case in cases()["checks"].as_array().expect("checks") {
        let name = case["name"].as_str().expect("a name");
        let got = check(&items(&case["items"]));
        match (case["error"].as_str(), &got) {
            (None, Ok(())) => {}
            (Some(text), Err(error)) if error == text => {}
            (want, _) => failures.push(format!("{name}: got {got:?}, want {want:?}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// A rectangle or a radius that is not finite, which JSON cannot carry, is refused as the spec states.
// contract: surfaces.top-layer.items-are-checked-before-layout
#[test]
fn the_top_layer_refuses_numbers_that_are_not_finite() {
    let item = |rect: Rect, radius: f64| TopLayerItem {
        id: "a".into(),
        rect,
        radius,
    };
    let square = Rect {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    };
    for (item, want) in [
        (
            item(
                Rect {
                    x: f64::NAN,
                    ..square
                },
                0.0,
            ),
            r#"top layer item "a" geometry must contain finite numbers"#,
        ),
        (
            item(
                Rect {
                    w: f64::INFINITY,
                    ..square
                },
                0.0,
            ),
            r#"top layer item "a" geometry must contain finite numbers"#,
        ),
        (
            item(square, f64::INFINITY),
            r#"top layer item "a" radius +Inf is not a finite number from 0"#,
        ),
    ] {
        assert_eq!(check(&[item]), Err(want.to_string()));
    }
}

// A point goes to the top layer only inside one of its items.
// contract: surfaces.top-layer.hit-inside-items-only
#[test]
fn the_top_layer_hits() {
    let mut failures = Vec::new();
    for case in cases()["hits"].as_array().expect("hits") {
        let name = case["name"].as_str().expect("a name");
        let (x, y) = (
            case["point"]["x"].as_f64().expect("x"),
            case["point"]["y"].as_f64().expect("y"),
        );
        let want = case["top"].as_bool().expect("top");
        let got = hit(&items(&case["items"]), x, y);
        if got != want {
            failures.push(format!(
                "{name}: ({x}, {y}) goes to the top layer: {got}, want {want}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// The first request that holds an item creates the top layer, and every later request keeps it.
// contract: surfaces.top-layer.created-once-and-kept
#[test]
fn the_top_layer_lifecycles() {
    let mut failures = Vec::new();
    for case in cases()["lifecycles"].as_array().expect("lifecycles") {
        let name = case["name"].as_str().expect("a name");
        let mut state = State::default();
        for (i, request) in case["requests"]
            .as_array()
            .expect("requests")
            .iter()
            .enumerate()
        {
            let request = items(request);
            let count = request.len();
            let creates = state.apply(request);
            let (want_creates, want_exists) = (
                case["creates"][i].as_bool().expect("creates"),
                case["exists"][i].as_bool().expect("exists"),
            );
            if creates != want_creates || state.exists != want_exists || state.items.len() != count
            {
                failures.push(format!(
                    "{name}: request {i} creates {creates}, exists {}, holds {} items; want {want_creates}, {want_exists}, {count}",
                    state.exists,
                    state.items.len()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
