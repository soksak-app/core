//! Replays every case of the plugin UI protocol table (docs/spec/cases/plugin-ui-protocol.json) through the reader of
//! sok, and checks the vocabulary and the caps against docs/spec/plugin-ui.json.

use serde::Deserialize;
use serde_json::Value;
use soksak_sok::ui_protocol::{
    DEFAULT_UI_CAPS, UI_VOCABULARY, UiCaps, UiSurface, apply_ui_message,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CapsJson {
    nodes: usize,
    state_bytes: usize,
    patch_ops: usize,
    window_rows: usize,
}

impl CapsJson {
    fn caps(&self) -> UiCaps {
        UiCaps {
            nodes: self.nodes,
            state_bytes: self.state_bytes,
            patch_ops: self.patch_ops,
            window_rows: self.window_rows,
        }
    }
}

#[derive(Deserialize)]
struct ReplyJson {
    outcome: String,
    current: u64,
}

#[derive(Deserialize)]
struct RefusalJson {
    reason: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    name: String,
    before: UiSurface,
    command: String,
    params: Value,
    max_bytes: Option<usize>,
    reply: Option<ReplyJson>,
    after: Option<UiSurface>,
    refusal: Option<RefusalJson>,
}

#[derive(Deserialize)]
struct Cases {
    caps: CapsJson,
    cases: Vec<Case>,
}

fn spec_text(name: &str) -> String {
    let path = format!("{}/../../../docs/spec/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

// contract: sok.ui-protocol.replays-the-cases
#[test]
fn the_reader_replays_the_plugin_ui_protocol_cases() {
    let table: Cases =
        serde_json::from_str(&spec_text("cases/plugin-ui-protocol.json")).expect("case table JSON");
    assert!(!table.cases.is_empty(), "the case table holds no case");
    let caps = table.caps.caps();
    let mut failures = vec![];
    for case in &table.cases {
        let mut surface = case.before.clone();
        let result = apply_ui_message(
            &mut surface,
            &case.command,
            &case.params,
            &caps,
            case.max_bytes,
        );
        match (&case.refusal, &case.reply, result) {
            (Some(want), None, Err(got)) => {
                if got.reason != want.reason || got.text != want.text {
                    failures.push(format!(
                        "{}: refusal {} {:?}, want {} {:?}",
                        case.name, got.reason, got.text, want.reason, want.text
                    ));
                }
                if surface != case.before {
                    failures.push(format!(
                        "{}: the refusal changed the surface to {surface:?}",
                        case.name
                    ));
                }
            }
            (None, Some(want), Ok((got, undo))) => {
                if got.outcome != want.outcome || got.current != want.current {
                    failures.push(format!(
                        "{}: reply {} {}, want {} {}",
                        case.name, got.outcome, got.current, want.outcome, want.current
                    ));
                }
                match &case.after {
                    Some(after) if surface == *after => {}
                    after => failures.push(format!(
                        "{}: surface {surface:?}, want {after:?}",
                        case.name
                    )),
                }
                undo.undo(&mut surface);
                if surface != case.before {
                    failures.push(format!(
                        "{}: undo gives {surface:?}, want {:?}",
                        case.name, case.before
                    ));
                }
            }
            (_, _, Err(got)) => failures.push(format!(
                "{}: refused {} {:?}",
                case.name, got.reason, got.text
            )),
            (_, _, Ok((got, _))) => failures.push(format!(
                "{}: applied with {} {}",
                case.name, got.outcome, got.current
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// contract: sok.ui-protocol.holds-the-values-of-the-spec
#[test]
fn the_default_caps_and_vocabulary_are_those_of_the_spec() {
    let spec: Value = serde_json::from_str(&spec_text("plugin-ui.json")).expect("plugin-ui.json");
    assert_eq!(spec["vocabulary"].as_str(), Some(UI_VOCABULARY));
    let caps: CapsJson =
        serde_json::from_value(spec["caps"].clone()).expect("caps of plugin-ui.json");
    assert_eq!(caps.caps(), DEFAULT_UI_CAPS);
}
