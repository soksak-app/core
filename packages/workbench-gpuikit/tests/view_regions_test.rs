//! The composition and region calls of the views of the gpuikit workbench
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions): `composition.declaration` answers the declared
//! composition of the surface of the view, `composition.place` places one complete snapshot with the next composition revision of the
//! window, and `composition.report` records a failure of the composition, as the page and the mygo workbench answer them.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// tab returns the stored tab id of notes.
fn tab(id: &str) -> Value {
    json!({"id": id, "plugin": "notes", "title": id, "role": null, "origin": {"directory": "/work"}})
}

/// composition returns the composition that notes declares: a document region page, an image region screen and the overlay menu.
fn composition() -> Value {
    json!({
        "kind": "view", "page": "index.html",
        "regions": [{"name": "page", "kind": "document", "input": "native"}, {"name": "screen", "kind": "image", "sidecar": "notes-host"}],
        "overlays": ["menu"],
    })
}

/// model returns the window main that shows the project p, whose card a holds the tab a1 of notes, a plugin whose view declares the
/// regions of [composition].
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let manifests = vec![json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "dependencies": {"notes-host": "^1.0.0"},
        "surface": {"composition": composition()},
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1")]}}},
                "leader": "a", "lastCard": 1, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws frames
/// until its calls have run. The host answers a subscription of a document with the handle 4.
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
            "viewSourceOrigins" => Ok(json!({"views": {"a1": 2}})),
            "documentSubscribe" => Ok(json!({"handle": 4})),
            "documentGo" => Ok(json!(true)),
            "documentLoad" if argument["url"] == "refused" => Err("load refused".to_string()),
            "documentAttach" if argument["document"] == "refused" => {
                Err("the document region refused is attached".to_string())
            }
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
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

/// view_call sends the view call command with params from the view of a1 of generation 2 with the id id and returns the result or the
/// error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    id: u64,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": "a1", "plugin": "notes", "generation": 2, "id": id, "command": command, "params": params});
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

/// calls returns the argument of each host call name in their order.
fn calls(record: &Record, name: &str) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(called, _)| called == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// error_records returns the fields of each record `workbench.record.error` that the window queued or wrote to the log of the host.
fn error_records(shell: &Entity<Shell>, cx: &mut VisualTestContext, record: &Record) -> Vec<Value> {
    let mut records: Vec<Value> = calls(record, "log")
        .into_iter()
        .flat_map(|argument| {
            argument["request"]["events"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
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
    records
}

/// shown returns the texts of the errors that the window shows.
fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| failure.text.clone())
            .collect()
    })
}

/// The view reads the composition that its surface declares, with the regions and the overlays of the declaration
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions).
#[test]
fn a_view_reads_the_declared_composition_of_its_surface() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let declared = composition();
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "composition.declaration",
            Value::Null
        ),
        Ok(json!({"kind": "view", "regions": declared["regions"], "overlays": ["menu"]}))
    );
}

/// Each place of a view sends one complete snapshot through `compositionPlace` with the surface of the view and the next composition
/// revision of the window; a place without the arrays regions and overlays is refused with the text of the page and takes no
/// revision.
#[test]
fn each_place_of_a_view_takes_the_next_revision_of_the_window() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let regions = json!([{"name": "page", "x": 0, "y": 0, "w": 10, "h": 10}]);
    let place = |regions: &Value, overlays: Value| json!({"regions": regions, "overlays": overlays, "surface": "b1"});
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "composition.place",
            place(&regions, json!([]))
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            2,
            "composition.place",
            json!({"regions": []})
        ),
        Err("view call composition.place requires the arrays regions and overlays".to_string())
    );
    assert_eq!(
        view_call(&shell, cx, &record, 3, "composition.place", json!("x")),
        Err("view call composition.place requires an object".to_string())
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            4,
            "composition.place",
            place(&json!([]), json!([]))
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        calls(&record, "compositionPlace"),
        vec![
            json!({"surface": "a1", "revision": 1, "regions": regions, "overlays": []}),
            json!({"surface": "a1", "revision": 2, "regions": [], "overlays": []}),
        ]
    );
}

/// A report of the composition is recorded as an error at the place before its first `": "`, as the page records a line, and shows
/// nothing; a report that is no non-empty text is refused.
#[test]
fn a_composition_report_is_recorded_at_its_place() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "composition.report",
            json!("region page: no frame")
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &record, 2, "composition.report", json!("lost")),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &record, 3, "composition.report", json!("")),
        Err("view call composition.report requires a non-empty text".to_string())
    );
    let records = error_records(&shell, cx, &record);
    assert!(
        records.contains(&json!({"where": "region page", "text": "no frame"})),
        "{records:?}"
    );
    assert!(
        records.contains(&json!({"where": "workbench", "text": "lost"})),
        "{records:?}"
    );
    let shown = shown(&shell, cx);
    assert!(
        !shown
            .iter()
            .any(|text| text.contains("no frame") || text == "lost"),
        "{shown:?}"
    );
}
