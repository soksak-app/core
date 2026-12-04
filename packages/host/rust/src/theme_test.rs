use std::collections::HashMap;
use std::sync::Arc;

use serde_json::json;

use super::{Theme, get, is_dark};
use crate::framework::Manager;
use crate::test_framework::FixtureFrontend;
use crate::windows::{WindowData, Windows, register_records};

// The theme query answers the theme that the window record holds, with its tokens as an object, and the scheme dark is the dark
// appearance of the window (docs/spec/native-surfaces.md#view-surfaces).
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
