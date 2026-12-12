//! The composition and region calls of the views of the gpuikit workbench
//! ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions): `composition.declaration` answers the declared
//! composition of the surface of the view, `composition.place` places one complete snapshot with the next composition revision of the
//! window, `composition.report` records a failure of the composition, the `document.*` calls run the document operations of the
//! surface, `document.attach` through the region record, the `image.*` calls run the image operations of the surface, and a view receives the region events that it subscribed to through
//! `runtime.native.on`, as the page and the mygo workbench answer them.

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
    view_regions::ViewRegions,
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
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "viewSourceOrigins" => Ok(json!({"views": {"a1": 2}})),
            "documentSubscribe" => Ok(json!({"handle": 4})),
            "documentGo" => Ok(json!(true)),
            "documentLoad" if argument["url"] == "refused" => Err("load refused".to_string()),
            "documentAttach" if argument["document"] == "refused" => {
                Err("the document region refused is attached".to_string())
            }
            "documentDetach" if argument["document"] == "busy" => {
                Err("the document region busy is busy".to_string())
            }
            "viewEvent" if argument["data"]["document"] == "gone" => {
                Err("the view is gone".to_string())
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
            argument["events"]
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

/// events returns `[surface, generation, data]` of each view event event that the window sent through `viewEvent`, in their order.
fn events(record: &Record, event: &str) -> Vec<Value> {
    calls(record, "viewEvent")
        .into_iter()
        .filter(|argument| argument["event"] == event)
        .map(|argument| {
            json!([
                argument["surface"],
                argument["generation"],
                argument["data"]
            ])
        })
        .collect()
}

/// documents returns the names of the document regions that the region record holds for the surface a1.
fn documents(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| shell.read(cx).document_regions("a1"))
}

/// The document operations of a view run as host calls of its surface with the named fields of the call only, so a surface in the
/// params reaches no host call; `document.subscribe` answers the handle of the reply of the host, and a refusal of the host or a
/// call without a region name is the refusal of the call.
#[test]
fn a_view_runs_the_document_operations_of_its_surface_with_the_named_fields() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut call =
        |id: u64, command: &str, params: Value| view_call(&shell, cx, &record, id, command, params);
    assert_eq!(
        call(
            1,
            "document.load",
            json!({"name": "page", "url": "https://a.test/", "surface": "b1"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(2, "document.zoom", json!({"name": "page", "zoom": 1.5})),
        Ok(Value::Null)
    );
    assert_eq!(
        call(3, "document.go", json!({"name": "page", "action": "back"})),
        Ok(json!(true))
    );
    assert_eq!(
        call(
            4,
            "document.go",
            json!({"name": "page", "action": "entry", "offset": -1})
        ),
        Ok(json!(true))
    );
    assert_eq!(
        call(
            5,
            "document.capture",
            json!({"name": "page", "options": {"rect": null}})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            6,
            "document.boxes",
            json!({"name": "page", "selector": "a", "properties": ["href"]})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            7,
            "document.post",
            json!({"name": "page", "message": {"x": 1}})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            8,
            "document.subscribe",
            json!({"name": "page", "stream": "elements"})
        ),
        Ok(json!(4))
    );
    assert_eq!(
        call(
            9,
            "document.unsubscribe",
            json!({"name": "page", "handle": 4})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            10,
            "document.load",
            json!({"name": "page", "url": "refused"})
        ),
        Err("load refused".to_string())
    );
    assert_eq!(
        call(11, "document.load", json!({"url": "https://a.test/"})),
        Err("view call document.load requires a non-empty region name".to_string())
    );
    assert_eq!(
        call(12, "document.post", json!("page")),
        Err("view call document.post requires an object".to_string())
    );
    let sent = |name: &str| calls(&record, name);
    assert_eq!(
        sent("documentLoad"),
        vec![
            json!({"surface": "a1", "document": "page", "url": "https://a.test/"}),
            json!({"surface": "a1", "document": "page", "url": "refused"}),
        ]
    );
    assert_eq!(
        sent("documentZoom"),
        vec![json!({"surface": "a1", "document": "page", "zoom": 1.5})]
    );
    assert_eq!(
        sent("documentGo"),
        vec![
            json!({"surface": "a1", "document": "page", "action": "back"}),
            json!({"surface": "a1", "document": "page", "action": "entry", "offset": -1}),
        ]
    );
    assert_eq!(
        sent("documentCapture"),
        vec![json!({"surface": "a1", "document": "page", "options": {"rect": null}})]
    );
    assert_eq!(
        sent("documentBoxes"),
        vec![json!({"surface": "a1", "document": "page", "selector": "a", "properties": ["href"]})]
    );
    assert_eq!(
        sent("documentPost"),
        vec![json!({"surface": "a1", "document": "page", "message": {"x": 1}})]
    );
    assert_eq!(
        sent("documentSubscribe"),
        vec![json!({"surface": "a1", "document": "page", "stream": "elements"})]
    );
    assert_eq!(
        sent("documentUnsubscribe"),
        vec![json!({"surface": "a1", "document": "page", "handle": 4})]
    );
}

/// `document.attach` attaches through the region record: the window stores no session history of a tab, so the region attaches
/// without an interactionState and answers `{history: false}`, and the record holds the region until its detach, a refused attach
/// or the end of its view ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[test]
fn a_document_attaches_through_the_region_record() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "document.attach",
            json!({"name": "page"})
        ),
        Ok(json!({"history": false}))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            2,
            "document.attach",
            json!({"name": "refused"})
        ),
        Err("the document region refused is attached".to_string())
    );
    assert_eq!(
        calls(&record, "documentAttach"),
        vec![
            json!({"surface": "a1", "document": "page"}),
            json!({"surface": "a1", "document": "refused"}),
        ]
    );
    assert_eq!(documents(&shell, cx), vec!["page".to_string()]);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            3,
            "document.detach",
            json!({"name": "page"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        calls(&record, "documentDetach"),
        vec![json!({"surface": "a1", "document": "page"})]
    );
    assert_eq!(documents(&shell, cx), Vec::<String>::new());
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            4,
            "document.attach",
            json!({"name": "page"})
        ),
        Ok(json!({"history": false}))
    );
    assert_eq!(documents(&shell, cx), vec!["page".to_string()]);
    let ended = json!({"surface": "a1", "generation": 2});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_ended(&ended, cx)));
    settle(cx);
    assert_eq!(documents(&shell, cx), Vec::<String>::new());
}

/// A detach that the host refuses keeps the region in the region record, because the host still holds the region, and a detach that
/// the host answers drops it ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions).
#[test]
fn the_region_record_drops_a_region_when_the_host_answers_its_detach() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "document.attach",
            json!({"name": "busy"})
        ),
        Ok(json!({"history": false}))
    );
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            2,
            "document.detach",
            json!({"name": "busy"})
        ),
        Err("the document region busy is busy".to_string())
    );
    assert_eq!(documents(&shell, cx), vec!["busy".to_string()]);
}

/// A region event whose delivery the host refuses to the current view document of a held surface is the shown error
/// `view event <name>: <reason>`, and a refused delivery to a view document that ended meanwhile is dropped without an error
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions).
#[test]
fn a_refused_delivery_of_a_region_event_is_a_shown_error() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "runtime.native.on",
            json!({"name": "document-state"})
        ),
        Ok(Value::Null)
    );
    let gone = json!({"surface": "a1", "document": "gone", "state": {}});
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.region_event("document-state", &gone, cx)
        })
    });
    settle(cx);
    assert_eq!(
        shown(&shell, cx),
        vec!["view event document-state: the view is gone".to_string()]
    );
    let ended = json!({"surface": "a1", "generation": 2});
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.region_event("document-state", &gone, cx);
            shell.view_ended(&ended, cx);
        })
    });
    settle(cx);
    assert_eq!(events(&record, "document-state").len(), 2);
    assert_eq!(shown(&shell, cx).len(), 1, "{:?}", shown(&shell, cx));
}

/// A view receives each region event of its surface that it subscribed to through `runtime.native.on`, with the data of the host,
/// through `viewEvent`; an event that it did not subscribe to and an event of another surface do not reach it.
#[test]
fn a_view_receives_the_region_events_that_it_subscribed_to() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    for (id, name) in [(1, "document-state"), (2, "document-capture")] {
        assert_eq!(
            view_call(
                &shell,
                cx,
                &record,
                id,
                "runtime.native.on",
                json!({"name": name})
            ),
            Ok(Value::Null)
        );
    }
    let state = json!({"surface": "a1", "document": "page", "state": {"url": "https://a.test/"}});
    let other = json!({"surface": "b1", "document": "page", "state": {}});
    let message = json!({"surface": "a1", "document": "page", "message": {"x": 1}});
    let captured = json!({"surface": "a1", "document": "page", "id": 3});
    for (name, payload) in [
        ("document-state", &state),
        ("document-state", &other),
        ("document-message", &message),
        ("document-capture", &captured),
    ] {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.region_event(name, payload, cx)));
        settle(cx);
    }
    assert_eq!(
        events(&record, "document-state"),
        vec![json!(["a1", 2, state])]
    );
    assert_eq!(events(&record, "document-message"), Vec::<Value>::new());
    assert_eq!(
        events(&record, "document-capture"),
        vec![json!(["a1", 2, captured])]
    );
    let ended = json!({"surface": "a1", "generation": 2});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_ended(&ended, cx)));
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.region_event("document-state", &state, cx)
        })
    });
    settle(cx);
    assert_eq!(events(&record, "document-state").len(), 1);
}

/// The image operations of a view run as host calls of its surface with the region as `name` and the named fields of the call only,
/// a call without a region name is refused, and the view receives the `image-event` of its surface that it subscribed to.
#[test]
fn a_view_runs_the_image_operations_of_its_surface_with_the_named_fields() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut call =
        |id: u64, command: &str, params: Value| view_call(&shell, cx, &record, id, command, params);
    assert_eq!(
        call(
            1,
            "image.attach",
            json!({"name": "screen", "sidecar": "notes-host", "surface": "b1"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(2, "image.focus", json!({"name": "screen"})),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            3,
            "image.caret",
            json!({"name": "screen", "x": 1, "y": 2, "width": 3, "height": 4})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(4, "image.text", json!({"name": "screen", "text": "ls"})),
        Ok(Value::Null)
    );
    assert_eq!(
        call(5, "image.detach", json!({"name": "screen"})),
        Ok(Value::Null)
    );
    assert_eq!(
        call(6, "image.focus", json!({"name": ""})),
        Err("view call image.focus requires a non-empty region name".to_string())
    );
    assert_eq!(
        call(7, "runtime.native.on", json!({"name": "image-event"})),
        Ok(Value::Null)
    );
    let sent = |name: &str| calls(&record, name);
    assert_eq!(
        sent("imageAttach"),
        vec![json!({"surface": "a1", "name": "screen", "sidecar": "notes-host"})]
    );
    assert_eq!(
        sent("imageFocus"),
        vec![json!({"surface": "a1", "name": "screen"})]
    );
    assert_eq!(
        sent("imageCaret"),
        vec![json!({"surface": "a1", "name": "screen", "x": 1, "y": 2, "width": 3, "height": 4})]
    );
    assert_eq!(
        sent("imageText"),
        vec![json!({"surface": "a1", "name": "screen", "text": "ls"})]
    );
    assert_eq!(
        sent("imageDetach"),
        vec![json!({"surface": "a1", "name": "screen"})]
    );
    let event =
        json!({"surface": "a1", "name": "screen", "event": {"type": "focus", "focused": true}});
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.region_event("image-event", &event, cx)
        })
    });
    settle(cx);
    assert_eq!(
        events(&record, "image-event"),
        vec![json!(["a1", 2, event])]
    );
}

/// While a placement that leaves a surface out runs, the composition of its view sends no placement, and after the host took that
/// placement the view also detaches and unsubscribes nothing, because the host closed its regions; a failed placement resumes the
/// composition, and a placement that holds the surface again ends the release
/// ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
#[test]
fn a_placement_that_leaves_a_surface_out_pauses_its_composition() {
    let mut regions = ViewRegions::default();
    regions.placing(["a1".to_string()]);
    assert!(regions.composition_paused("a1"));
    assert!(!regions.released("a1"));
    assert!(!regions.composition_paused("b1"));
    regions.placed(false, |_| true);
    assert!(!regions.composition_paused("a1"));
    regions.placing(["a1".to_string()]);
    regions.placed(true, |surface| surface != "a1");
    assert!(regions.composition_paused("a1"));
    assert!(regions.released("a1"));
    regions.placing(Vec::new());
    regions.placed(true, |surface| surface == "a1");
    assert!(!regions.composition_paused("a1"));
    assert!(!regions.released("a1"));
}

/// After the placement that closed the tab of a view, the composition calls of that view are answered with null and send no host
/// call: the host removed its composition and closed its regions with the place
/// ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
#[test]
fn a_view_whose_surface_a_place_left_out_places_and_detaches_nothing() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            1,
            "document.attach",
            json!({"name": "page"})
        ),
        Ok(json!({"history": false}))
    );
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.tab.close", &json!({"tab": "a1"}), cx);
            cx.notify();
        })
    });
    settle(cx);
    let closers = [
        "compositionPlace",
        "documentDetach",
        "documentUnsubscribe",
        "imageDetach",
    ];
    let before: Vec<usize> = closers
        .iter()
        .map(|name| calls(&record, name).len())
        .collect();
    let mut call =
        |id: u64, command: &str, params: Value| view_call(&shell, cx, &record, id, command, params);
    assert_eq!(
        call(
            2,
            "composition.place",
            json!({"regions": [], "overlays": []})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            3,
            "document.unsubscribe",
            json!({"name": "page", "handle": 4})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(4, "document.detach", json!({"name": "page"})),
        Ok(Value::Null)
    );
    assert_eq!(
        call(5, "image.detach", json!({"name": "screen"})),
        Ok(Value::Null)
    );
    let after: Vec<usize> = closers
        .iter()
        .map(|name| calls(&record, name).len())
        .collect();
    assert_eq!(after, before, "the host calls {closers:?}");
    assert_eq!(documents(&shell, cx), Vec::<String>::new());
}
