//! The undo toast of the settings tab: its text, its quiet keys and the command that undoes it
//! ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).

use std::time::{Duration, Instant};

use serde_json::json;
use soksak_workbench_gpuikit::{
    settings_undo::{DELAY, Undo, quiet, text, toast_id},
    shell::Model,
};

/// model returns the model of a window that shows no project, whose settings tab is open.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "keeper", "title": "Keeper"}]},
    }}});
    let manifests = [
        json!({"id": "keeper", "name": "Keeper", "mark": "K", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.settings.open = true;
    model
}

/// undo returns a toast of key in scope from old to new.
fn undo(key: &str, scope: &str, old: serde_json::Value, reset: bool) -> Undo {
    Undo {
        serial: 1,
        key: key.into(),
        label: key.into(),
        scope: scope.into(),
        old,
        new: json!(null),
        mode: None,
        reset,
        text: String::new(),
    }
}

#[test]
fn the_toast_lasts_five_seconds_and_the_quiet_keys_show_none() {
    assert_eq!(DELAY.as_millis(), 5000);
    for key in [
        "sets",
        "links",
        "diagnostics.log",
        "diagnostics.performance",
        "files.win.order",
        "files.card.order",
    ] {
        assert!(quiet(key), "{key}");
    }
    assert!(!quiet("dim"));
}

#[test]
fn the_text_names_a_side_lists_an_order_and_shows_a_switch_as_on_or_off() {
    assert_eq!(
        text("left", "left", &json!(true), &json!(false)),
        "왼쪽 사이드바 보이기: 켬 → 끔"
    );
    assert_eq!(
        text(
            "sidebarOrder",
            "sidebarOrder",
            &json!([]),
            &json!(["left", "right", "top", "bottom"])
        ),
        "배치 순서: 왼쪽 → 오른쪽 → 위 → 아래"
    );
    assert_eq!(
        text("dim", "흐리게", &json!(false), &json!(true)),
        "흐리게: 끔 → 켬"
    );
}

#[test]
fn the_undo_runs_the_old_value_the_old_theme_or_the_reset_of_a_new_project_value() {
    assert_eq!(
        undo("dim", "common", json!(false), false).command(),
        (
            "core.settings.change",
            json!({"key": "dim", "value": false, "scope": "common"})
        )
    );
    assert_eq!(
        undo("dim", "project", json!(false), true).command(),
        (
            "core.settings.reset",
            json!({"keys": ["dim"], "scope": "project"})
        )
    );
    let mut theme = undo("theme", "common", json!("midnight"), false);
    theme.mode = Some(json!("dark"));
    assert_eq!(
        theme.command(),
        (
            "core.settings.theme",
            json!({"name": "midnight", "mode": "dark", "scope": "common"})
        )
    );
}

#[test]
fn the_undo_toast_runs_on_the_deadline_of_the_toasts_and_stands_while_held() {
    let mut model = model();
    model.settings.undo = Some(undo("dim", "common", json!(false), false));
    let id = toast_id(1);
    let now = Instant::now();
    model.sync_toast_deadlines(now);
    assert_eq!(model.next_toast_expiry(now), Some(DELAY));
    let later = now + Duration::from_millis(1000);
    model.hold_toast(&id, true, later);
    assert_eq!(model.next_toast_expiry(later), None);
    let back = later + Duration::from_millis(60_000);
    model.hold_toast(&id, false, back);
    assert!(!model.expire_toasts(back + Duration::from_millis(3999)));
    assert!(model.settings.undo.is_some());
    assert!(model.expire_toasts(back + Duration::from_millis(4000)));
    assert_eq!(model.settings.undo, None);
    model.sync_toast_deadlines(back + Duration::from_millis(4000));
    assert_eq!(model.next_toast_expiry(back), None);
}

#[test]
fn a_new_undo_toast_starts_its_own_deadline() {
    let mut model = model();
    model.settings.undo = Some(undo("dim", "common", json!(false), false));
    let now = Instant::now();
    model.sync_toast_deadlines(now);
    let mut next = undo("dim", "common", json!(true), false);
    next.serial = 2;
    model.settings.undo = Some(next);
    let later = now + Duration::from_millis(3000);
    model.sync_toast_deadlines(later);
    assert_eq!(model.next_toast_expiry(later), Some(DELAY));
}

#[test]
fn the_settings_tab_status_reports_the_undo_toast() {
    let mut model = model();
    assert_eq!(model.settings_tab_status()["undo"], json!(null));
    let mut shown = undo("dim", "common", json!(false), false);
    shown.label = "흐리게".into();
    shown.new = json!(true);
    model.settings.undo = Some(shown);
    assert_eq!(
        model.settings_tab_status()["undo"],
        json!({"key": "dim", "label": "흐리게", "old": false, "new": true})
    );
}
