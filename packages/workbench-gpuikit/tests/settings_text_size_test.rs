//! The settings tab and the project home are in no card and in no frame chrome
//! ([rendering](../../../docs/spec/text-size.md#rendering)): a text metric of them whose name ends in `-at-base` is the size setting
//! times the metric over `text-base`, any other text metric is a length, and no text size factor scales either, as the case
//! `docs/spec/cases/settings-text-size.json` gives them, as the page and mygo read it.

use gpui_kit::Pixels;
use soksak_workbench_gpuikit::{
    components_home::HomeLook, components_settings::SettingsPane, shell::Applied,
};

/// applied returns the applied settings of the theme midnight in the dark scheme at the size setting size and the text size factor
/// text_size.
fn applied(size: f32, text_size: f32) -> Applied {
    Applied {
        theme: "midnight".to_string(),
        mode: "dark".to_string(),
        scheme: "dark".to_string(),
        text_size,
        gap: 12.,
        radius: 10.,
        font: "mono-system".to_string(),
        size,
    }
}

// contract: settings.text-size.texts-are-their-metrics
#[test]
fn the_settings_texts_are_their_metrics_at_no_text_size_factor() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec/cases/settings-text-size.json");
    let text = std::fs::read_to_string(&path).expect("the settings text case");
    let file: serde_json::Value =
        serde_json::from_str(&text).expect("the settings text case is JSON");
    let cases = file["cases"].as_array().expect("the cases");
    assert!(!cases.is_empty(), "settings-text-size.json has no case");
    for case in cases {
        let name = case["name"].as_str().expect("a name");
        let number = |key: &str| case[key].as_f64().expect("a number") as f32;
        let (size, text_size) = (number("size"), number("textSize"));
        // The settings tab and the project home draw with the look of a page, which is in no card and in no frame chrome.
        let look = applied(size, text_size).page().expect("the page look");
        let pane =
            SettingsPane::declared("midnight", "dark", look.size).expect("the settings pane");
        let home = HomeLook::declared(&look);
        let px = |value: Pixels| f32::from(value);
        let drawn: [(&str, &str, f32); 18] = [
            ("settings tab", "set-text", px(pane.text)),
            ("settings tab", "set-text-sm", px(pane.text_sm)),
            ("settings tab", "set-text-help", px(pane.text_help)),
            ("settings tab", "set-text-xs", px(pane.text_xs)),
            ("settings tab", "set-text-kbd", px(pane.text_kbd)),
            ("settings tab", "set-head-title", px(pane.head_title)),
            ("settings tab", "text-small-at-base", px(pane.text_small)),
            (
                "settings tab",
                "text-caption-at-base",
                px(pane.text_caption),
            ),
            ("project home", "set-text", home.text),
            ("project home", "set-text-sm", home.mark_text),
            ("project home", "set-text-help", home.text_help),
            ("project home", "set-text-xs", home.text_xs),
            ("project home", "set-text-kbd", home.kbd_text),
            ("project home", "home-name-text", home.name_text),
            ("project home", "home-search-text", home.search_text),
            ("project home", "text-caption-at-base", home.caption),
            ("project home", "text-control-at-base", home.control_text),
            (
                "look",
                "text-caption-at-base",
                px(look.text("text-caption-at-base")),
            ),
        ];
        for (place, metric, value) in drawn {
            let want = case["texts"][metric]
                .as_f64()
                .unwrap_or_else(|| panic!("{name}: the case has no text {metric}"))
                as f32;
            assert!(
                (value - want).abs() < 1e-3,
                "{name}: {metric} of the {place} at size {size} and text size {text_size} = {value}, want {want}"
            );
        }
    }
}
