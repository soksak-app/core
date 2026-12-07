use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};

use super::{Theme, get, is_dark};
use crate::framework::Manager;
use crate::test_framework::FixtureFrontend;
use crate::windows::{WindowData, Windows, register_records};

// The theme query answers the theme that the window record holds, with its tokens as an object, and the scheme dark is the dark
// appearance of the window (docs/spec/native-surfaces.md#view-surfaces).
// contract: view.theme.query-answers-the-held-theme
#[test]
fn the_theme_query_answers_the_theme_that_the_window_holds() {
    let app = crate::test_framework::application();
    let window = app
        .webview_of(Arc::new(FixtureFrontend::named("theme")), "theme")
        .window();
    let records = Arc::new(WindowData::default());
    let windows = Windows::default();
    register_records(&windows, "theme", records.clone());
    app.manage(windows);
    assert_eq!(
        serde_json::to_value(get(&window).unwrap()).unwrap(),
        json!({"scheme": "", "tokens": {}}),
        "a new window holds the empty theme"
    );
    assert_eq!(is_dark(&window), Ok(false));
    *records.theme.0.lock().unwrap() = Theme {
        scheme: "dark".into(),
        tokens: HashMap::from([("surface".to_string(), "#101010".to_string())]),
    };
    assert_eq!(
        serde_json::to_value(get(&window).unwrap()).unwrap(),
        json!({"scheme": "dark", "tokens": {"surface": "#101010"}})
    );
    assert_eq!(is_dark(&window), Ok(true));
}

// The theme argument of setTheme of each case of docs/spec/cases/theme-arguments.json is held as it was sent or refused with the
// text of the case, as the Go host reads it.
// contract: view.theme.set-argument
#[test]
fn the_theme_argument_of_each_case() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spec/cases/theme-arguments.json"
    );
    let file: Value = serde_json::from_str(
        &std::fs::read_to_string(path).expect("theme-arguments.json is readable"),
    )
    .expect("theme-arguments.json is JSON");
    let mut failures = Vec::new();
    for case in file["cases"].as_array().expect("cases is a list") {
        let name = case["name"].as_str().expect("a case has a name");
        let got = crate::arguments::decode::<Theme>("theme", &case["theme"])
            .map(|theme| serde_json::to_value(theme).expect("a theme is JSON"));
        match case["error"].as_str() {
            None if got.as_ref() == Ok(&case["theme"]) => {}
            None => failures.push(format!("{name}: read {got:?}, want {}", case["theme"])),
            Some(text) if got.as_ref().err().map(String::as_str) == Some(text) => {}
            Some(text) => failures.push(format!("{name}: read {got:?}, want the error {text:?}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
