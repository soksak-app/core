use super::*;

// A text over the bound is cut to the bound, backed up to the start of a character; a text within the bound is kept whole.
// contract: cli.event-bounds.cut-keeps-whole-characters
#[test]
fn cut_text_keeps_whole_characters_within_the_bound() {
    assert_eq!(cut_text("short", 5), ("short".to_string(), false));
    // "\u{e9}" is two bytes, so a bound of 2 inside "a\u{e9}b" keeps only "a".
    assert_eq!(cut_text("a\u{e9}b", 2), ("a".to_string(), true));
    assert_eq!(cut_text("abcdef", 3), ("abc".to_string(), true));
}

// A value whose text fits the bound is its compact JSON text and no count of produced bytes.
// contract: cli.event-bounds.value-within-the-bound-is-its-text
#[test]
fn bounded_serialize_of_a_value_within_the_bound_is_its_json_text() {
    let value = serde_json::json!({"a": {"x": true}, "b": [1, "two", null]});
    assert_eq!(
        bounded_serialize(&value, 1024).expect("serialization"),
        (r#"{"a":{"x":true},"b":[1,"two",null]}"#.to_string(), None)
    );
}

// A value whose text is over the bound gives the first limit bytes of the text and the number of bytes that the
// serialization wrote, which is greater than the bound.
// contract: cli.event-bounds.value-over-the-bound-stops-at-the-bound
#[test]
fn bounded_serialize_of_a_value_over_the_bound_stops_at_the_bound() {
    let value = serde_json::json!({"text": "x".repeat(100)});
    let (text, produced) = bounded_serialize(&value, 20).expect("serialization");
    assert_eq!(text, format!(r#"{{"text":"{}"#, "x".repeat(11)));
    assert!(
        produced.is_some_and(|produced| produced > 20),
        "produced {produced:?}"
    );
    assert_eq!(bounded_json(&value, 20), (text, true));
}

// The fields of an event over EVENT_FIELDS_LIMIT_BYTES are stored as the head of their text with the count of the bytes that
// the serialization wrote; fields within the bound are stored whole.
// contract: cli.event-bounds.fields-over-the-bound-keep-the-head
#[test]
fn fields_over_the_bound_keep_the_head_and_the_count_of_bytes() {
    let small = Fields::of(&serde_json::json!({"name": "probe"})).expect("fields");
    assert_eq!(small.text.get(), r#"{"name":"probe"}"#);
    assert_eq!(small.truncated, None);
    let large = Fields::of(&serde_json::json!({"text": "y".repeat(EVENT_FIELDS_LIMIT_BYTES)}))
        .expect("fields");
    let stored: serde_json::Value = serde_json::from_str(large.text.get()).expect("JSON");
    let head = stored["head"].as_str().expect("head");
    assert_eq!(head.len(), EVENT_HEAD_BYTES);
    assert!(head.starts_with(r#"{"text":"yyy"#), "head {head:?}");
    assert!(
        large
            .truncated
            .is_some_and(|produced| produced > EVENT_FIELDS_LIMIT_BYTES),
        "truncated {:?}",
        large.truncated
    );
}
