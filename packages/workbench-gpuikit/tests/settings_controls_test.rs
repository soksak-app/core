//! The controls of the settings tab come from the page model, not from the drawn elements: each component of a page lists its controls
//! from its own fields, and the status walks them in document order ([status](../../../docs/spec/settings.md#status)).

use serde_json::json;
use soksak_workbench_gpuikit::settings_controls::{Command, Control, status};

/// The walk numbers the controls of each name from 0 in document order, so a name that comes back after another name keeps counting.
#[test]
fn the_walk_numbers_the_controls_of_each_name_in_document_order() {
    let controls = vec![
        Control::new("core.settings-tab.nav", "모양"),
        Control::new("core.settings-tab.dot", "사용 중"),
        Control::new("core.settings-tab.nav", "터미널"),
    ];
    let indexes: Vec<_> = status(&controls)
        .iter()
        .map(|control| (control["name"].clone(), control["index"].clone()))
        .collect();
    assert_eq!(
        indexes,
        vec![
            (json!("core.settings-tab.nav"), json!(0)),
            (json!("core.settings-tab.dot"), json!(0)),
            (json!("core.settings-tab.nav"), json!(1)),
        ]
    );
}

/// A control reports the key or the set of its command params as its key, its command with its params, and its label; a control
/// without a command reports null, without params the empty params, and a control states no value, no options and no primary mark
/// unless its component gives them.
#[test]
fn a_control_reports_its_key_its_command_and_its_label() {
    let controls = vec![
        Control::new("core.settings-tab.nav", "모양").command(Command::new(
            "core.settings-tab.nav",
            json!({"page": "look"}),
        )),
        Control::new("core.settings-tab.reset", "되돌리기")
            .command(Command::new("core.settings.reset", json!({"key": "theme"}))),
        Control::new("core.settings-tab.set", "세트").command(Command::new(
            "core.settings-tab.set",
            json!({"set": "work"}),
        )),
        Control::new("core.settings-tab.find", ""),
        Control::new("core.settings-tab.add", "추가")
            .disabled(true)
            .primary(true),
    ];
    assert_eq!(
        status(&controls),
        vec![
            json!({"name": "core.settings-tab.nav", "index": 0, "key": null, "label": "모양",
                "command": {"name": "core.settings-tab.nav", "params": {"page": "look"}},
                "value": null, "disabled": false, "primary": false, "options": null}),
            json!({"name": "core.settings-tab.reset", "index": 0, "key": "theme", "label": "되돌리기",
                "command": {"name": "core.settings.reset", "params": {"key": "theme"}},
                "value": null, "disabled": false, "primary": false, "options": null}),
            json!({"name": "core.settings-tab.set", "index": 0, "key": "work", "label": "세트",
                "command": {"name": "core.settings-tab.set", "params": {"set": "work"}},
                "value": null, "disabled": false, "primary": false, "options": null}),
            json!({"name": "core.settings-tab.find", "index": 0, "key": null, "label": "",
                "command": null, "value": null, "disabled": false, "primary": false, "options": null}),
            json!({"name": "core.settings-tab.add", "index": 0, "key": null, "label": "추가",
                "command": null, "value": null, "disabled": true, "primary": true, "options": null}),
        ]
    );
}

/// A control states its value and its options when its component shows them, as a Segmented shows its choices and the chosen one.
#[test]
fn a_control_reports_its_value_and_its_options() {
    let controls = vec![
        Control::new("core.settings-tab.scope", "범위")
            .value(json!("global"))
            .options(json!(["global", "project"])),
    ];
    let reported = status(&controls);
    assert_eq!(reported[0]["value"], json!("global"));
    assert_eq!(reported[0]["options"], json!(["global", "project"]));
}

/// The commands of a part are a list of named gestures: each gesture holds one command, a later command of a gesture replaces the
/// earlier one, and press is the command that the control of the part reports.
#[test]
fn the_commands_of_a_part_are_one_command_per_named_gesture() {
    use soksak_workbench_gpuikit::settings_controls::{Gesture, Gestures};
    let rename = Command::new("core.rename.begin", json!({"kind": "group"}));
    let commands = Gestures::default()
        .on(Gesture::Press, Command::new("core.card.focus", json!({})))
        .on(Gesture::DoublePress, rename.clone())
        .on(Gesture::Press, Command::new("core.card.focus", json!({"card": "a"})));
    assert_eq!(
        commands.press(),
        Some(&Command::new("core.card.focus", json!({"card": "a"})))
    );
    assert_eq!(commands.get(Gesture::DoublePress), Some(&rename));
    assert_eq!(commands.get(Gesture::Drag), None);
    assert_eq!(
        [Gesture::Press, Gesture::DoublePress, Gesture::Drag].map(Gesture::name),
        ["press", "doublePress", "drag"]
    );
}
