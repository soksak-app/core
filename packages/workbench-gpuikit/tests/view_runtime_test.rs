//! The runtime calls of the views of the gpuikit workbench that read the window ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)):
//! `runtime.settings.read` answers the values of the settings of the plugin of the view without its secret settings, whose value no
//! settings file holds ([secret settings](../../../docs/spec/settings.md#secret-settings)), and `runtime.settings.on` sends the event
//! `settings` with the values through `viewEvent` when they change; `runtime.log.levels.on` makes the view follow the levels of the
//! policy in force; `runtime.shortcuts.read` answers the rows of the shortcut table that hold while a view has the keyboard;
//! `runtime.contributions` answers the connected items of an extension point of the plugin of the view and
//! `runtime.contributions.fail` makes one of them invalid ([extension points](../../../docs/spec/plugins.md#extension-points)); and
//! `runtime.error` records the error that a view shows on its own page. The page and mygo answer the same
//! (`packages/plugin-api/view-answer.js`, `packages/workbench-mygo/src/view_calls.go`).

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    app::EVENTS_LEFT,
    binder::Binder,
    host_calls::Calls,
    plugin_state::accept,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// SHORTCUTS is the shortcut table of the gpuikit workbench.
const SHORTCUTS: &str = include_str!("../src/shortcuts.json");

/// entry returns the installed entry of the plugin id with the package `@x/<id>` and a plugin.json of the members members, with the
/// description, the maker, the mark and the icon that the reader of plugin.json requires.
fn entry(id: &str, members: Value) -> Value {
    let mut manifest = json!({"description": format!("About {id}."), "maker": "soksak", "mark": "N",
                              "icon": "<path d=\"M2 2h12\"/>"});
    for (key, value) in members.as_object().expect("the members") {
        manifest[key] = value.clone();
    }
    json!({"id": id, "package": format!("@x/{id}"), "version": "1.0.0", "folder": format!("/installed/{id}"), "manifest": manifest})
}

/// model returns the window main that loaded probe and tidy and shows the project p, whose card a holds the tab a1 of probe. probe
/// declares the extension point language and the settings wrap, a Toggle, title, a text, and token, a secret that probe reads; tidy
/// contributes one item that matches the schema of language and one that does not.
fn model() -> Model {
    let probe = entry(
        "probe",
        json!({
            "id": "probe", "name": "Probe",
            "surface": {"composition": {"kind": "view", "page": "index.html"}},
            "extends": {"language": {"version": "1.2.0",
                "schema": {"type": "object", "properties": {"extensions": {"type": "array", "items": {"type": "string"}}}}}},
            "settings": [{"id": "main", "label": "Probe", "description": "Probe settings.", "sections": [{
                "id": "keys", "label": "Keys", "items": [
                    {"component": "Toggle", "key": "wrap", "label": "Wrap", "default": false},
                    {"component": "Text", "kind": "text", "key": "title", "label": "Title", "maxLength": 40, "default": "Notes"},
                    {"component": "Text", "kind": "secret", "consumer": "probe", "key": "token", "label": "Token"},
                ],
            }]}],
        }),
    );
    let tidy = entry(
        "tidy",
        json!({"id": "tidy", "name": "Tidy", "contributes": {"probe.language": [
            {"range": "^1.0.0", "module": "ui/a.js", "extensions": ["md"]},
            {"range": "^1.0.0", "module": "ui/b.js", "extensions": "md"},
        ]}}),
    );
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let accepted = accept(&json!({"plugins": [probe, tidy]})).expect("the installed plugins");
    let mut model = Model::accepted("main", &environment, accepted).expect("the accepted model");
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [
                    {"id": "a1", "plugin": "probe", "title": "a1", "role": null, "origin": {"directory": null}},
                ]}}},
                "leader": "a", "lastCard": 1, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws frames
/// until its calls have run.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "pluginsState" => Ok(
                json!({"core": "1.0.0", "registry": null, "index": null, "folders": 2, "firstRun": false,
                    "starter": null, "held": [], "installed": {"format": 3, "plugins": {}, "sidecars": {}}}),
            ),
            "sidecarsOutdated" => Ok(json!([])),
            _ => Ok(Value::Null),
        }
    });
    let model = model();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record)
}

/// settle draws frames until the calls of the window have run.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
}

/// view_call sends the view call command with params from the view of a1 of probe of generation 2 with the id id and returns the
/// result or the error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    id: u64,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": "a1", "plugin": "probe", "generation": 2, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    settle(cx);
    let reply = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .rev()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
        .map(|(_, argument)| argument.clone())
        .unwrap_or_else(|| panic!("no reply to the view call {id}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// events returns `(surface, generation, data)` of each event name that the window sent through `viewEvent`, in their order.
fn events(record: &Record, name: &str) -> Vec<(Value, Value, Value)> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(call, argument)| call == "viewEvent" && argument["event"] == name)
        .map(|(_, argument)| {
            (
                argument["surface"].clone(),
                argument["generation"].clone(),
                argument["data"].clone(),
            )
        })
        .collect()
}

/// errors returns the fields `{where, text}` of each record `workbench.record.error` that the window sent to the writer of the host.
fn errors(record: &Record) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, _)| name == "log")
        .flat_map(|(_, argument)| {
            argument["request"]["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .filter(|event| event["event"] == "workbench.record.error")
        .map(|event| json!({"where": event["fields"]["where"], "text": event["fields"]["text"]}))
        .collect()
}

/// perform runs the core command command with params in the window and draws frames until its calls have run.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform(command, &params, cx);
            cx.notify();
        })
    });
    settle(cx);
}

/// A view reads the values of the settings of its plugin, in which a secret setting has no member, because the keychain holds its
/// value and only `core.settings.secret.read` reads it; a following view receives the values again after a change of one of them,
/// and no event after a change of a setting of the window.
#[test]
fn a_view_reads_and_follows_the_settings_of_its_plugin_without_its_secrets() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(&shell, cx, &record, 1, "runtime.settings.read", Value::Null),
        Ok(json!({"wrap": false, "title": "Notes"}))
    );
    assert_eq!(
        view_call(&shell, cx, &record, 2, "runtime.settings.on", Value::Null),
        Ok(Value::Null)
    );
    assert_eq!(events(&record, "settings"), vec![], "no value changed");
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "probe.wrap", "value": true, "scope": "common"}),
    );
    assert_eq!(
        events(&record, "settings"),
        vec![(
            json!("a1"),
            json!(2),
            json!({"wrap": true, "title": "Notes"})
        )],
        "a change of a setting of probe"
    );
    perform(
        &shell,
        cx,
        "core.settings.change",
        json!({"key": "gap", "value": 0, "scope": "common"}),
    );
    assert_eq!(
        events(&record, "settings").len(),
        1,
        "a change of a setting of the window sends nothing"
    );
}

/// A view follows the stored levels of the policy in force with `runtime.log.levels.on`, which the window takes from the host event
/// `log-policy` and does not leave: each policy whose levels differ from the levels that the view was sent last reaches the view as
/// the event `log.levels`, and a value of another form shows its error.
#[test]
fn a_view_follows_the_log_levels() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(&shell, cx, &record, 1, "runtime.log.levels.on", Value::Null),
        Ok(Value::Null)
    );
    assert!(
        !EVENTS_LEFT.contains(&"log-policy"),
        "the window reads the event log-policy"
    );
    let policy = |cx: &mut VisualTestContext, published: Value| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.log_policy(&published, cx)));
        settle(cx);
    };
    let traced = json!({"workbench": "trace", "view": "error"});
    policy(cx, json!({"classes": traced}));
    policy(cx, json!({"classes": traced}));
    assert_eq!(
        events(&record, "log.levels"),
        vec![(json!("a1"), json!(2), traced.clone())],
        "the same levels again send nothing"
    );
    let quiet = json!({"workbench": "error", "view": "error"});
    policy(cx, json!({"classes": quiet}));
    assert_eq!(
        events(&record, "log.levels"),
        vec![
            (json!("a1"), json!(2), traced),
            (json!("a1"), json!(2), quiet)
        ]
    );
    policy(cx, json!({"levels": {}}));
    assert_eq!(
        events(&record, "log.levels").len(),
        2,
        "no event of a refused value"
    );
    assert!(
        errors(&record).contains(&json!({"where": "log-policy",
            "text": "log-policy: the event is not {classes}: {\"levels\":{}}"})),
        "{:?}",
        errors(&record)
    );
}

/// A view reads the rows of the shortcut table that hold while it has the keyboard, a row of the workbench and a row of the view, as
/// `{key, owner, command}` in the order of the table.
#[test]
fn a_view_reads_the_shortcuts_of_the_workbench_and_of_the_view() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let table: Value = serde_json::from_str(SHORTCUTS).expect("shortcuts.json");
    let rows: Vec<Value> = table["shortcuts"]
        .as_array()
        .expect("the rows")
        .iter()
        .filter(|row| row["owner"] == "workbench" || row["owner"] == "view")
        .map(|row| json!({"key": row["key"], "owner": row["owner"], "command": row["command"]}))
        .collect();
    assert!(!rows.is_empty(), "the table holds rows of the workbench");
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "runtime.shortcuts.read",
            Value::Null
        ),
        Ok(Value::Array(rows))
    );
}

/// A provider reads the connected items of its extension point with their module under the core root; fail makes one item invalid
/// with `extend failed: <reason>`, which `core.contributions` reports and the error display shows, and leaves the other items. A
/// point that the provider does not declare, an empty reason and an item that is not connected are refused.
#[test]
fn a_provider_reads_the_items_of_its_point_and_fails_one() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "runtime.contributions",
            json!({"point": "language"})
        ),
        Ok(
            json!([{"plugin": "tidy", "index": 0, "item": {"extensions": ["md"]},
            "module": "soksak://core/modules/@x/tidy/ui/a.js", "folder": "/installed/tidy"}])
        )
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            2,
            "runtime.contributions",
            json!({"point": "format"})
        ),
        Err("extension point format is not declared by probe".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            3,
            "runtime.contributions.fail",
            json!({"point": "language", "plugin": "tidy", "index": 0, "reason": ""})
        ),
        Err("view call runtime.contributions.fail requires a non-empty reason".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            4,
            "runtime.contributions.fail",
            json!({"point": "language", "plugin": "tidy", "index": 1, "reason": "no"})
        ),
        Err(
            "view call runtime.contributions.fail: language has no connected item 1 of tidy"
                .to_string()
        )
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            5,
            "runtime.contributions.fail",
            json!({"point": "language", "plugin": "tidy", "index": 0, "reason": "the module threw"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            6,
            "runtime.contributions",
            json!({"point": "language"})
        ),
        Ok(json!([]))
    );
    let failed = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .contributions
            .iter()
            .find(|item| item["plugin"] == "tidy" && item["index"] == 0)
            .map(|item| (item["state"].clone(), item["reason"].clone()))
    });
    assert_eq!(
        failed,
        Some((json!("invalid"), json!("extend failed: the module threw")))
    );
    assert!(
        errors(&record).contains(
            &json!({"where": "plugin tidy contribution probe.language 1",
            "text": "probe.language 기여 1: extend failed: the module threw"})
        ),
        "{:?}",
        errors(&record)
    );
}

/// A view records the error that it shows on its own page as `surface <surface> <where>: <text>`; a place that is empty, holds a
/// control character or `: `, and an empty text are refused and record nothing.
#[test]
fn a_view_records_the_error_that_it_shows() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "runtime.error",
            json!({"where": "save", "text": "disk full"})
        ),
        Ok(Value::Null)
    );
    let place = Err(
        "view call runtime.error requires a non-empty where without a control character or \": \""
            .to_string(),
    );
    for (id, params) in (2..).zip([
        json!({"where": "", "text": "x"}),
        json!({"where": "a: b", "text": "x"}),
        json!({"where": "a\nb", "text": "x"}),
        json!({"text": "x"}),
    ]) {
        assert_eq!(
            view_call(&shell, cx, &record, id, "runtime.error", params.clone()),
            place,
            "{params}"
        );
    }
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            9,
            "runtime.error",
            json!({"where": "save", "text": ""})
        ),
        Err("view call runtime.error requires a non-empty text".to_string())
    );
    let recorded: Vec<Value> = errors(&record)
        .into_iter()
        .filter(|error| {
            error["where"]
                .as_str()
                .is_some_and(|place| place.starts_with("surface a1"))
        })
        .collect();
    assert_eq!(
        recorded,
        vec![json!({"where": "surface a1 save", "text": "disk full"})]
    );
}
