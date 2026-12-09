use std::collections::BTreeMap;

use serde::Serialize;

use super::{json_number, json_value, write_json, write_json_string};

#[derive(Serialize)]
struct Rect {
    x: f64,
    width: f64,
}

#[derive(Serialize)]
struct Snapshot {
    #[serde(rename = "itemRects")]
    item_rects: Vec<Rect>,
    scale: Option<f32>,
    names: BTreeMap<String, f64>,
}

fn snapshot() -> Snapshot {
    Snapshot {
        item_rects: vec![Rect { x: 1.0, width: 2.0 }, Rect { x: 3.0, width: 4.0 }],
        scale: Some(2.0),
        names: BTreeMap::from([("main".to_string(), 0.5)]),
    }
}

#[test]
fn a_json_write_refuses_a_number_json_cannot_carry_with_its_path() {
    let mut value = snapshot();
    value.item_rects[1].width = f64::NAN;
    assert_eq!(
        write_json(&value),
        Err("itemRects[1].width is NaN, which JSON cannot carry".to_string())
    );

    let mut value = snapshot();
    value.scale = Some(f32::INFINITY);
    assert_eq!(
        write_json_string(&value),
        Err("scale is Infinity, which JSON cannot carry".to_string())
    );

    let mut value = snapshot();
    value.names.insert("main".to_string(), f64::NEG_INFINITY);
    assert_eq!(
        json_value(&value),
        Err("names.main is -Infinity, which JSON cannot carry".to_string())
    );

    assert_eq!(
        write_json(&f64::NAN),
        Err("the value is NaN, which JSON cannot carry".to_string())
    );
}

#[test]
fn a_json_write_of_finite_numbers_is_the_text_of_serde_json() {
    let value = snapshot();
    assert_eq!(write_json(&value), Ok(serde_json::to_vec(&value).unwrap()));
    assert_eq!(
        write_json_string(&value),
        Ok(serde_json::to_string(&value).unwrap())
    );
    assert_eq!(
        json_value(&value),
        Ok(serde_json::to_value(&value).unwrap())
    );
    assert_eq!(
        write_json(&serde_json::json!({"a": [1, 2.5, null, "x"]})),
        Ok(br#"{"a":[1,2.5,null,"x"]}"#.to_vec())
    );
}

#[test]
fn a_json_number_refuses_a_number_json_cannot_carry_with_its_path() {
    assert_eq!(
        json_number("document.x", f64::NAN),
        Err("document.x is NaN, which JSON cannot carry".to_string())
    );
    assert_eq!(
        json_number("y", f32::NEG_INFINITY),
        Err("y is -Infinity, which JSON cannot carry".to_string())
    );
    assert_eq!(json_number("x", 1.5f32), Ok(serde_json::json!(1.5)));
    assert_eq!(json_number("x", 2.0), Ok(serde_json::json!(2.0)));
}
