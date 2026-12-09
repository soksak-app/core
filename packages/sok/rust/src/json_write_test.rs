use std::collections::BTreeMap;

use serde::de::IntoDeserializer;
use serde::{Deserialize, Serialize};

use super::{Finite, json_number, json_value, write_json, write_json_string};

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

#[test]
fn a_finite_number_refuses_a_number_json_cannot_carry_with_its_path() {
    assert_eq!(
        Finite::at("window.width", f64::NAN),
        Err("window.width is NaN, which JSON cannot carry".to_string())
    );
    assert_eq!(
        Finite::at("scale", f32::INFINITY),
        Err("scale is Infinity, which JSON cannot carry".to_string())
    );
    assert_eq!(
        Finite::try_from(f64::NEG_INFINITY),
        Err("the value is -Infinity, which JSON cannot carry".to_string())
    );
    assert_eq!(Finite::try_from(1.5f32).map(f64::from), Ok(1.5));
    assert_eq!(Finite::at("x", 2.0).map(Finite::get), Ok(2.0));
}

#[test]
fn a_json_member_of_a_finite_number_is_its_number() {
    let width = Finite::at("width", 12.5f32).unwrap();
    assert_eq!(
        serde_json::json!({"width": width}),
        serde_json::json!({"width": 12.5})
    );
    assert_eq!(write_json_string(&width), Ok("12.5".to_string()));
}

#[test]
fn a_finite_number_read_from_configuration_refuses_a_number_json_cannot_carry() {
    let read: Result<Finite, _> = serde_json::from_str("3.25");
    assert_eq!(read.map(Finite::get).ok(), Some(3.25));
    let refused = Finite::deserialize(f64::NAN.into_deserializer());
    assert_eq!(
        refused.map_err(|error: serde::de::value::Error| error.to_string()),
        Err("the value is NaN, which JSON cannot carry".to_string())
    );
}

#[test]
fn a_whole_number_is_finite_in_a_constant() {
    const EIGHTY: Finite = Finite::whole(80);
    assert_eq!(EIGHTY.get(), 80.0);
    assert_eq!(json_value(&EIGHTY), Ok(serde_json::json!(80.0)));
}

// A setting, a configuration file and a host reply enter as JSON text that serde_json parses. Its parser refuses a number
// out of the range of f64 (NumberOutOfRange in de.rs) and NaN and Infinity are no JSON tokens, so a parsed Value holds only
// finite numbers, and as_f64 of a parsed number is finite. A Value built from a computed f64 turns NaN into null instead
// (Number::from_f64), which is why a computed number reaches a write through Finite (docs/spec/hosts.md#rules).
#[test]
fn a_value_parsed_from_json_text_holds_only_finite_numbers() {
    for text in [
        "NaN",
        "Infinity",
        "-Infinity",
        "1e400",
        "-1e400",
        r#"{"textSize": 1e309}"#,
        r#"{"scale": [1, NaN]}"#,
    ] {
        assert!(
            serde_json::from_str::<serde_json::Value>(text).is_err(),
            "the text {text} parses into a Value"
        );
    }
    let read: serde_json::Value = serde_json::from_str(
        r#"{"big": 1.7976931348623157e308, "small": -1.7976931348623157e308, "tiny": 1e-400}"#,
    )
    .expect("finite numbers parse");
    for (name, number) in read.as_object().expect("an object") {
        let number = number.as_f64().expect("a number");
        assert!(number.is_finite(), "{name} parses to {number}");
    }
    assert_eq!(serde_json::Value::from(f64::NAN), serde_json::Value::Null);
    assert_eq!(serde_json::json!(f64::INFINITY), serde_json::Value::Null);
}
