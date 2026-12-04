use super::*;

use std::cmp::Ordering;

// Versions compare by their numeric parts, so 1.10.0 is above 1.9.0.
// contract: cli.manifest.versions-compare-by-their-numeric-parts
#[test]
fn versions_compare_by_their_numeric_parts() {
    let cases = [
        ("1.10.0", "1.9.0", Ordering::Greater),
        ("1.2.3", "1.2.3", Ordering::Equal),
        ("0.0.9", "0.1.0", Ordering::Less),
        ("2.0.0", "10.0.0", Ordering::Less),
    ];
    for (a, b, want) in cases {
        assert_eq!(compare_version(a, b), want, "{a} against {b}");
    }
}

// A range is one of the forms *, x.y.z, ^x.y.z, ~x.y.z, >=x.y.z and >=x.y.z <a.b.c with the lower bound below the upper
// bound, or a union of forms joined by " || "; any other text is no range.
// contract: cli.manifest.range-is-a-declared-form
#[test]
fn a_range_is_one_of_the_declared_forms_or_a_union_of_them() {
    for text in [
        "*",
        "1.2.3",
        "^1.2.3",
        "~0.0.1",
        ">=1.2.3",
        ">=1.0.0 <2.0.0",
        "^1.0.0 || >=3.0.0 <4.0.0",
    ] {
        assert!(is_range(Some(&Value::from(text))), "{text:?} is no range");
    }
    let others = [
        Value::from(""),
        Value::from("1.2"),
        Value::from("01.2.3"),
        Value::from("^~1.2.3"),
        Value::from("~^1.2.3"),
        Value::from(">=2.0.0 <1.0.0"),
        Value::from(">=1.0.0  <2.0.0"),
        Value::from("1.2.3 ||"),
        Value::from("latest"),
        Value::from(3),
    ];
    for value in others {
        assert!(!is_range(Some(&value)), "{value} is a range");
    }
    assert!(!is_range(None));
}

// The text of a value is the text that the template of the reader shows: null, a list joined by commas with null entries
// empty, [object Object], and undefined for an absent member; a length counts UTF-16 code units.
// contract: cli.manifest.value-text-follows-the-reader
#[test]
fn the_text_of_a_value_is_the_text_of_the_reader() {
    let value: Map<String, Value> =
        serde_json::from_str(r#"{"list":[1,null,"a",true],"none":null,"object":{},"number":1.5}"#)
            .expect("object");
    let cases = [
        ("list", "1,,a,true"),
        ("none", "null"),
        ("object", "[object Object]"),
        ("number", "1.5"),
        ("missing", "undefined"),
    ];
    for (key, want) in cases {
        assert_eq!(js_field_text(&value, key), want, "{key}");
    }
    assert_eq!(utf16_length("a\u{e9}\u{1F600}"), 4);
}

// A side order holds left, right, top and bottom once each, and a module path is a .js path inside the package.
// contract: cli.manifest.side-order-and-module-path-follow-the-reader
#[test]
fn a_side_order_and_a_module_path_follow_the_reader() {
    let orders = [
        (serde_json::json!(["top", "left", "bottom", "right"]), true),
        (serde_json::json!(["left", "left", "top", "bottom"]), false),
        (serde_json::json!(["left", "right", "top"]), false),
    ];
    for (order, want) in orders {
        assert_eq!(is_side_order(&order), want, "{order}");
    }
    for (path, want) in [
        ("ui/page.js", true),
        ("/ui/page.js", false),
        ("ui/../page.js", false),
        ("ui/page.mjs", false),
        ("", false),
    ] {
        assert_eq!(is_module_path(Some(&Value::from(path))), want, "{path:?}");
    }
}
