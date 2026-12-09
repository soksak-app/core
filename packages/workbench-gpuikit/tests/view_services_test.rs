//! The view calls that the gpuikit workbench answers with a host call or with what the window holds, as the main page and the mygo
//! workbench answer them ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    view_calls::{Call, Route, route},
    view_services::{error_line, link},
};

#[allow(dead_code)]
fn call(command: &str, params: Value) -> Call {
    Call {
        surface: "a1".to_string(),
        plugin: "notes".to_string(),
        generation: 3,
        id: 7,
        command: command.to_string(),
        params,
        cids: None,
    }
}

#[test]
fn the_error_and_the_link_calls_are_routed() {
    assert_eq!(route("runtime.error"), Route::RuntimeError);
    assert_eq!(route("runtime.links.open"), Route::RuntimeLinksOpen);
}

/// `runtime.error` takes `{where, text}` and records `surface <surface> <where>: <text>`; a where with a control character or `: `
/// and an empty text are refused, and nothing is recorded.
#[test]
fn a_view_error_is_a_where_and_a_text() {
    assert_eq!(
        error_line("a1", &json!({"where": "load notes", "text": "gone"})),
        Ok(("surface a1 load notes".to_string(), "gone".to_string()))
    );
    let place = r#"view call runtime.error requires a non-empty where without a control character or ": ""#;
    for params in [
        json!({"where": "", "text": "gone"}),
        json!({"where": "a: b", "text": "gone"}),
        json!({"where": "a\u{7}", "text": "gone"}),
        json!({"text": "gone"}),
        Value::Null,
    ] {
        assert_eq!(error_line("a1", &params), Err(place.to_string()), "{params}");
    }
    for params in [json!({"where": "load"}), json!({"where": "load", "text": ""})] {
        assert_eq!(
            error_line("a1", &params),
            Err("view call runtime.error requires a non-empty text".to_string()),
            "{params}"
        );
    }
}

/// `runtime.links.open` takes a non-empty URL text, which the host call `linkOpen {url}` opens.
#[test]
fn a_link_is_a_non_empty_url() {
    assert_eq!(
        link(&json!("https://example.com")),
        Ok(json!({"url": "https://example.com"}))
    );
    assert_eq!(
        link(&json!("")),
        Err("view call runtime.links.open requires a non-empty URL".to_string())
    );
    assert_eq!(
        link(&json!(7)),
        Err("view call runtime.links.open requires a string".to_string())
    );
}
