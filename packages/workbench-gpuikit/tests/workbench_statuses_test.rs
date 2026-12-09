//! The statuses of the workbench that the model of the window answers alone ([exposure](../../../docs/spec/exposure.md)):
//! `core.screen` reports the shown screen and the open modal, `core.themes` the theme catalog of `workbench.json`, `core.projects`
//! each saved project with its pin and its open state, and `core.project` the shown project, as page and mygo report them.

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// WORKBENCH is the declaration of the workbench, whose themes `core.themes` reports in order.
const WORKBENCH: &str = include_str!("../src/workbench.json");

/// project returns the stored project id, whose record holds the members that the host stores, with its pin pinned.
fn project(id: &str, pinned: bool) -> Project {
    let layout = json!({"state": {"root": {"card": "main", "data": {"activeId": format!("{id}-tab"), "tabs": [
        {"id": format!("{id}-tab"), "plugin": "plain", "title": "Plain"},
    ]}}}, "leader": "main", "lastCard": 1, "focusedId": "main"});
    let mut record = json!({
        "id": id, "title": format!("project {id}"), "root": format!("/projects/{id}"), "color": "blue",
        "activeSpaceId": "s1", "spaces": [{"id": "s1", "title": "space 1", "layout": layout}], "settings": {},
    });
    if pinned {
        record["pinned"] = json!(true);
    }
    Project {
        id: id.into(),
        title: format!("project {id}"),
        root: format!("/projects/{id}"),
        pinned,
        settings: Map::new(),
        record,
    }
}

/// model returns the model of a window with the projects p, pinned, and q, of which shown is shown and open.
fn model(shown: Option<&str>) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = vec![project("p", true), project("q", false)];
    if let Some(id) = shown {
        model.open = vec![id.into()];
        model.shown = Some(id.into());
    }
    model
}

/// open opens a window of 1200 by 800 that shows model and draws its frames.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx)
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// status reads the status name: its value, or the message of its refusal.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Result<Value, String> {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
}

/// run runs command with params from the core caller and draws the next frame.
fn run(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    redraw(cx);
    answered
}

/// entry returns the entry of the project id in `core.projects` and `core.project`: its stored record with its pin and its open state.
fn entry(id: &str, pinned: bool, open: bool) -> Value {
    let mut entry = project(id, pinned).record;
    entry["pinned"] = json!(pinned);
    entry["open"] = json!(open);
    entry
}

/// `core.screen` reports `home` while the window shows no project and `workspace` while it shows one, and `modal` the open picker or
/// the open debug view, else null ([debug](../../../docs/spec/debug.md)).
#[test]
fn the_screen_status_reports_the_shown_screen_and_the_open_modal() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(None));
    assert_eq!(
        status(&shell, cx, "core.screen"),
        Ok(json!({"screen": "home", "modal": null}))
    );
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(Some("p")));
    assert_eq!(
        status(&shell, cx, "core.screen"),
        Ok(json!({"screen": "workspace", "modal": null}))
    );
    assert_eq!(
        run(
            &shell,
            cx,
            "core.card.menu",
            json!({"card": "main", "menu": "add"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        status(&shell, cx, "core.screen"),
        Ok(json!({"screen": "workspace", "modal": "picker"}))
    );
    assert_eq!(
        run(&shell, cx, "core.picker.close", json!({})),
        Ok(Value::Null)
    );
    assert_eq!(
        run(&shell, cx, "core.debug.open", json!({})),
        Ok(Value::Null)
    );
    assert_eq!(
        status(&shell, cx, "core.screen"),
        Ok(json!({"screen": "workspace", "modal": "debug"}))
    );
}

/// `core.themes` reports the theme catalog of `workbench.json` in its order.
#[test]
fn the_themes_status_reports_the_theme_catalog_in_order() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(None));
    let workbench: Value = serde_json::from_str(WORKBENCH).expect("workbench.json");
    assert_eq!(
        status(&shell, cx, "core.themes"),
        Ok(workbench["themes"].clone())
    );
}

/// `core.projects` reports every saved project in the saved order with its pin, false for a record without one, and whether a
/// window holds it open; `core.project` reports the shown project so, and null on the project home.
#[test]
fn the_project_statuses_report_the_saved_projects_and_the_shown_project() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(None));
    assert_eq!(
        status(&shell, cx, "core.projects"),
        Ok(json!([entry("p", true, false), entry("q", false, false)]))
    );
    assert_eq!(status(&shell, cx, "core.project"), Ok(Value::Null));
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(Some("q")));
    assert_eq!(
        status(&shell, cx, "core.projects"),
        Ok(json!([entry("p", true, false), entry("q", false, true)]))
    );
    assert_eq!(
        status(&shell, cx, "core.project"),
        Ok(entry("q", false, true))
    );
}

/// settings_model returns the model of model with the common value left true, the override left false of the project q, and q shown
/// when shown.
fn settings_model(shown: bool) -> Model {
    let mut model = model(shown.then_some("q"));
    model.common.insert("left".into(), json!(true));
    model.projects[1]
        .settings
        .insert("left".into(), json!(false));
    model
}

/// `core.settings` reports the effective value of each setting, of the declaration and of each loaded plugin, the common value of
/// each, the selected project, the keys that it overrides, and whether a change is still being saved
/// ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
#[test]
fn the_settings_status_reports_the_values_the_common_values_and_the_overrides() {
    let workbench: Value = serde_json::from_str(WORKBENCH).expect("workbench.json");
    let declared = workbench["settings"]["defaults"]
        .as_object()
        .expect("the declared defaults");
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, settings_model(true));
    let settings = status(&shell, cx, "core.settings").expect("the status core.settings");
    assert_eq!(settings["project"], "q", "{settings}");
    assert_eq!(settings["overridden"], json!(["left"]));
    assert_eq!(settings["saving"], false);
    assert_eq!(settings["values"]["left"], false);
    assert_eq!(settings["common"]["left"], true);
    assert_eq!(settings["values"]["theme"], declared["theme"]);
    assert_eq!(settings["common"]["theme"], declared["theme"]);
    assert_eq!(
        settings["values"]["plain.card.order"],
        workbench["settings"]["defaults"]["sidebarOrder"]
    );
    let mut keys: Vec<String> = declared.keys().cloned().collect();
    keys.extend(["gap", "radius", "font", "size", "plain.win.order"].map(String::from));
    for key in &keys {
        assert!(
            settings["values"].get(key).is_some(),
            "values has no {key}: {settings}"
        );
        assert!(
            settings["common"].get(key).is_some(),
            "common has no {key}: {settings}"
        );
    }
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, settings_model(false));
    let settings = status(&shell, cx, "core.settings").expect("the status core.settings");
    assert_eq!(settings["project"], Value::Null, "{settings}");
    assert_eq!(settings["overridden"], json!([]));
    assert_eq!(settings["values"]["left"], true);
}

/// agent_model returns the model of a window whose plugin plain declares the setting `plain.agent` of the category agent, which no
/// loaded plugin serves, with stored as its stored common value.
fn agent_model(stored: Option<&str>) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![json!({
        "id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#,
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "settings": [{"id": "main", "label": "Plain", "description": "Plain.", "sections": [{
            "id": "main", "label": "Plain",
            "items": [{"component": "Select", "key": "agent", "label": "Agent", "category": "agent"}],
        }]}],
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    if let Some(stored) = stored {
        model.common.insert("plain.agent".into(), json!(stored));
    }
    model
}

/// A plugin setting without a value has no member in `values`; `common` holds its stored common value while one is stored and has
/// no member otherwise ([status](../../../docs/spec/settings.md#status)).
#[test]
fn the_settings_status_reports_no_value_of_a_plugin_setting_without_one() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, agent_model(None));
    let settings = status(&shell, cx, "core.settings").expect("the status core.settings");
    assert_eq!(
        (
            settings["values"].get("plain.agent"),
            settings["common"].get("plain.agent")
        ),
        (None, None),
        "no value is stored and no plugin serves the category: {settings}"
    );
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, agent_model(Some("gone")));
    let settings = status(&shell, cx, "core.settings").expect("the status core.settings");
    assert_eq!(
        (
            settings["values"].get("plain.agent"),
            settings["common"].get("plain.agent")
        ),
        (None, Some(&json!("gone"))),
        "the stored value names no loaded plugin: {settings}"
    );
}

/// `core.window.workbench` reports the start of the workbench, a UUID that each build of the workbench renews, with its start time,
/// `complete` after the first presented frame, the visibility, the color scheme and the backing scale of the window, whether a
/// modal blurs the workbench, and the content size of the window in points
/// ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)).
#[test]
fn the_workbench_status_reports_the_start_and_the_window() {
    let mut app = TestAppContext::single();
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock")
        .as_millis() as f64;
    let (shell, cx) = open(&mut app, model(Some("p")));
    let workbench =
        status(&shell, cx, "core.window.workbench").expect("the status core.window.workbench");
    let (visible, scale) = cx.update(|window, _| (window.is_visible(), window.scale_factor()));
    let start = workbench["start"].as_str().expect("the start");
    let parts: Vec<usize> = start.split('-').map(str::len).collect();
    assert_eq!(parts, [8, 4, 4, 4, 12], "{workbench}");
    let started_at = workbench["startedAt"].as_f64().expect("the start time");
    assert!(started_at >= before, "{workbench}");
    assert_eq!(workbench["readyState"], "complete");
    assert_eq!(
        workbench["visibility"],
        if visible { "visible" } else { "hidden" }
    );
    assert_eq!(workbench["scheme"], "dark");
    assert_eq!(workbench["background"], false);
    assert_eq!(workbench["scale"], json!(scale));
    assert_eq!(workbench["width"], json!(1200.0));
    assert_eq!(workbench["height"], json!(800.0));
    assert_eq!(
        run(&shell, cx, "core.debug.open", json!({})),
        Ok(Value::Null)
    );
    let workbench =
        status(&shell, cx, "core.window.workbench").expect("the status core.window.workbench");
    assert_eq!(
        workbench["background"], true,
        "the debug view blurs the workbench"
    );
    let mut app = TestAppContext::single();
    let (other, cx) = open(&mut app, model(Some("p")));
    let again =
        status(&other, cx, "core.window.workbench").expect("the status core.window.workbench");
    assert_ne!(again["start"], json!(start), "a new build of the workbench");
}

/// `core.workbench.audit` reports the audit of the last frame as `{unbound}`
/// ([user interface](../../../docs/spec/exposure.md#user-interface)).
#[test]
fn the_audit_status_reports_the_unbound_elements_of_the_last_frame() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(Some("p")));
    let audit = status(&shell, cx, "core.workbench.audit");
    assert!(
        audit
            .as_ref()
            .is_ok_and(|audit| audit["unbound"].is_array()),
        "{audit:?}"
    );
}

/// `core.verify` verifies the plane that the last frame drew: its rows and the checks that have nothing to measure, listed apart
/// ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)).
#[test]
fn the_verification_status_reports_the_rows_of_the_drawn_plane() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(Some("p")));
    let verify = status(&shell, cx, "core.verify").expect("the verification");
    let names = |member: &str| -> Vec<String> {
        verify[member]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| row["name"].as_str())
            .map(str::to_string)
            .collect()
    };
    let row = verify["rows"].as_array().and_then(|rows| {
        rows.iter()
            .find(|row| row["name"] == "V2 판이 빈틈없이 덮임")
    });
    assert_eq!(row.map(|row| &row["ok"]), Some(&json!(true)), "{verify}");
    for name in [
        "V7c 미리 게시한 자리 == 그려진 자리",
        "V8 뷰가 transform 을 안 쓴다",
    ] {
        assert!(
            names("skipped").contains(&name.to_string()),
            "{name} in {verify}"
        );
    }
}

/// A failed verification of the drawn plane is one record `workbench.record.error` at the place `verify` that names each failed row,
/// and a read that measures the same line writes nothing more
/// ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)).
// contract: verify.failure-is-recorded
#[test]
fn a_failed_verification_is_recorded_once() {
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let logs = Arc::new(Mutex::new(Vec::<Value>::new()));
    let logged = logs.clone();
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "syncSurfaces" => Err("the host refused the placement".into()),
        "log" => {
            logged
                .lock()
                .expect("the logs")
                .push(argument["request"].clone());
            Ok(Value::Null)
        }
        _ => Ok(Value::Null),
    });
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app
        .add_window_view(move |window, cx| Shell::new(binder, model(Some("p")), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    let verify = status(&shell, cx, "core.verify").expect("the verification");
    status(&shell, cx, "core.verify").expect("the verification again");
    redraw(cx);
    let failed: Vec<String> = verify["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["ok"] != true)
        .map(|row| {
            format!(
                "{} ({})",
                row["name"].as_str().expect("a name"),
                row["note"].as_str().expect("a note")
            )
        })
        .collect();
    assert!(!failed.is_empty(), "{verify}");
    let mut records: Vec<Value> = logs
        .lock()
        .expect("the logs")
        .iter()
        .flat_map(|request| request["events"].as_array().cloned().into_iter().flatten())
        .filter(|event| event["event"] == "workbench.record.error")
        .map(|event| event["fields"].clone())
        .collect();
    cx.update(|_, cx| {
        records.extend(
            shell
                .read(cx)
                .model()
                .events
                .iter()
                .filter(|event| event.event == "workbench.record.error")
                .map(|event| event.fields.clone()),
        )
    });
    records.retain(|fields| fields["where"] == "verify");
    assert_eq!(
        records,
        vec![
            json!({"where": "verify", "text": format!("{} fail — {}", failed.len(), failed.join(" · "))})
        ]
    );
}

/// A verification whose line is the last line that the workbench wrote writes no record, also after layout runs between the two: the
/// workbench keeps its last line for its life
/// ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)).
// contract: verify.same-line-across-runs-is-recorded-once
#[test]
fn the_same_verification_line_across_layout_runs_is_recorded_once() {
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let logs = Arc::new(Mutex::new(Vec::<Value>::new()));
    let logged = logs.clone();
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "syncSurfaces" => Err("the host refused the placement".into()),
        "log" => {
            logged
                .lock()
                .expect("the logs")
                .push(argument["request"].clone());
            Ok(Value::Null)
        }
        _ => Ok(Value::Null),
    });
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app
        .add_window_view(move |window, cx| Shell::new(binder, model(Some("p")), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    let first = status(&shell, cx, "core.verify").expect("the verification");
    cx.simulate_resize(size(px(1100.), px(800.)));
    redraw(cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    let second = status(&shell, cx, "core.verify").expect("the verification after the runs");
    redraw(cx);
    let failed = |verify: &Value| -> Vec<Value> {
        verify["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["ok"] != true)
            .cloned()
            .collect()
    };
    assert_eq!(failed(&first), failed(&second), "{first} {second}");
    assert_ne!(first["failed"], json!(0), "{first}");
    let mut records: Vec<Value> = logs
        .lock()
        .expect("the logs")
        .iter()
        .flat_map(|request| request["events"].as_array().cloned().into_iter().flatten())
        .filter(|event| event["event"] == "workbench.record.error")
        .map(|event| event["fields"].clone())
        .collect();
    cx.update(|_, cx| {
        records.extend(
            shell
                .read(cx)
                .model()
                .events
                .iter()
                .filter(|event| event.event == "workbench.record.error")
                .map(|event| event.fields.clone()),
        )
    });
    records.retain(|fields| fields["where"] == "verify");
    assert_eq!(records.len(), 1, "{records:?}");
}

/// The project home draws no plane, so `core.verify` holds no row of a plane there.
#[test]
fn the_verification_status_of_the_home_holds_no_row_of_a_plane() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(&mut app, model(None));
    let home = status(&shell, cx, "core.verify").expect("the verification of the home");
    assert!(
        home["rows"]
            .as_array()
            .is_some_and(|rows| rows.iter().all(|row| row["name"] == "Surface presentation")),
        "{home}"
    );
    assert_eq!(home["skipped"], json!([]), "{home}");
}
