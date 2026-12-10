//! The dialogs of the views of the gpuikit workbench ([dialogs](../../../docs/spec/plugins.md#dialogs)): `runtime.dialog.open
//! {name, params}` adds the dialog surface `dialog/<window>/<plugin>/<name>` of a dialog that the plugin of the view declares, whose
//! seat is the content of the window below the title bar in the layer 30
//! ([dialog seat](../../../docs/spec/native-surfaces.md#dialog-seat)), and `runtime.dialog.close {result}` of the dialog view
//! removes it and answers the open call with result. Every other end of the open call removes the dialog: its cancel, the end of
//! the opener view, the close of the opener surface and the stop of the dialog view, whose reason the open call fails with. The shown
//! modal is a dialog surface for the host ([presentations](../../../docs/spec/plugins.md#presentations)).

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
    commands::runner,
    declarations::declarations,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
    view_calls::Registration,
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// DIALOG is the surface id of the dialog edit of notes in the window main.
const DIALOG: &str = "dialog/main/notes/edit";

/// MODAL is the surface id of the first modal of notes in the window main.
const MODAL: &str = "dialog/main/notes/@modal-1";

/// tab returns the stored tab id of notes.
fn tab(id: &str) -> Value {
    json!({"id": id, "plugin": "notes", "title": id, "role": null, "origin": {"directory": "/work"}})
}

/// model returns the window main that shows the project p, whose card a holds the tabs a1 and b1 of notes, a plugin that declares
/// the dialog edit, the presentation modal and the element notes.editor.
fn model() -> Model {
    model_of(
        json!({"composition": {"kind": "view", "page": "index.html"}, "presentations": ["tab", "modal"]}),
    )
}

/// model_of returns the window of [model] whose plugin notes declares surface.
fn model_of(surface: Value) -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let manifests = vec![json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": surface,
        "dialogs": {"edit": {"page": "ui/edit.html"}},
        "exposes": {"element": [{"name": "notes.editor"}]},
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
                "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1"), tab("b1")]}}},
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
    let (shell, cx, record, _) = open_model(app, model());
    (shell, cx, record)
}

/// open_model opens a window of 1200 by 800 whose shell shows model as open does, and returns its binder too.
fn open_model(
    app: &mut TestAppContext,
    model: Model,
) -> (Entity<Shell>, &mut VisualTestContext, Record, Rc<Binder>) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let bound = binder.clone();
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
            "exposureForward" if argument["method"] == "exposure.snapshot" => {
                Ok(json!({"result": view_snapshot()}))
            }
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record, bound)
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

/// send delivers the event `view-call` of the view of surface of generation 2 with the id id, the command and the params.
fn send(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    (surface, id): (&str, u64),
    command: &str,
    params: Value,
) {
    let call = json!({"surface": surface, "plugin": "notes", "generation": 2, "id": id, "command": command, "params": params});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    settle(cx);
}

/// cancel delivers the cancel of the call id of the view of surface.
fn cancel(shell: &Entity<Shell>, cx: &mut VisualTestContext, surface: &str, id: u64) {
    let call =
        json!({"surface": surface, "plugin": "notes", "generation": 2, "id": id, "cancel": true});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    settle(cx);
}

/// reply returns the result or the error message of the reply to the call id of the view of surface, or None while it has none.
fn reply(record: &Record, surface: &str, id: u64) -> Option<Result<Value, String>> {
    let reply = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .rev()
        .find(|(name, argument)| {
            name == "viewReply" && argument["surface"] == surface && argument["id"] == json!(id)
        })
        .map(|(_, argument)| argument.clone())?;
    Some(match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    })
}

/// call sends the call and returns its reply, which it requires.
fn call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    (surface, id): (&str, u64),
    command: &str,
    params: Value,
) -> Result<Value, String> {
    send(shell, cx, (surface, id), command, params);
    reply(record, surface, id).unwrap_or_else(|| panic!("no reply to the view call {surface} {id}"))
}

/// placed returns the request of the last `syncSurfaces` of the window.
fn placed(record: &Record) -> Value {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .rev()
        .find(|(name, _)| name == "syncSurfaces")
        .map(|(_, argument)| argument.clone())
        .expect("a placement")
}

/// dialog_entry returns the entry of the dialog surface in the last placement, or None.
fn dialog_entry(record: &Record) -> Option<Value> {
    entry_of(record, DIALOG)
}

/// entry_of returns the visible entry of the surface id in the last placement, or None.
fn entry_of(record: &Record, id: &str) -> Option<Value> {
    placed(record)["surfaces"]
        .as_array()
        .expect("the surfaces of the placement")
        .iter()
        .find(|entry| entry["id"] == id && entry["visible"] == true)
        .cloned()
}

/// answer runs command with params as a request of the endpoint does, draws frames until the calls of the window have run, and
/// returns the answer.
fn answer(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    settle(cx);
    answered
}

/// status returns the value of the status name of the window.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
}

/// A view opens a declared dialog of its plugin: the placement holds the dialog surface over the content of the window below the
/// title bar in the layer 30 with the start values of a dialog, `core.modal` and `core.surfaces` report it, a second open is
/// refused, a close of another view is refused, and the close of the dialog view removes it and answers the open call with its result.
#[test]
fn a_view_opens_a_declared_dialog_and_its_close_answers_the_open() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let open = "runtime.dialog.open";
    send(
        &shell,
        cx,
        ("a1", 1),
        open,
        json!({"name": "edit", "params": {"x": 1}}),
    );
    assert_eq!(
        reply(&record, "a1", 1),
        None,
        "the open waits for the close"
    );
    let request = placed(&record);
    let top = request["titlebar"].as_f64().expect("the title bar");
    let viewport = &request["viewport"];
    let entry = dialog_entry(&record).expect("the dialog surface in the placement");
    assert_eq!(
        [
            &entry["layer"],
            &entry["x"],
            &entry["y"],
            &entry["w"],
            &entry["h"]
        ],
        [
            &json!(30),
            &json!(0.),
            &json!(top),
            &viewport["width"],
            &json!(viewport["height"].as_f64().expect("the height") - top),
        ]
    );
    assert_eq!(
        [
            &entry["visible"],
            &entry["dim"],
            &entry["plugin"],
            &entry["composition"]
        ],
        [
            &json!(true),
            &json!(false),
            &json!("notes"),
            &json!({"kind": "view", "page": "ui/edit.html"}),
        ]
    );
    let start = &entry["start"];
    for (member, value) in [
        ("params", json!({"x": 1})),
        ("origin", json!({"directory": null})),
        ("project", json!({"id": "p", "root": "/projects/p"})),
        ("section", Value::Null),
        ("dialog", json!({"name": "edit", "opener": "a1"})),
        ("icon", Value::Null),
        ("diagnostics", Value::Null),
    ] {
        assert_eq!(start[member], value, "start {member}");
    }
    assert_eq!(
        status(&shell, cx, "core.modal"),
        json!({"id": DIALOG, "mode": "dialog", "document": null, "plugin": "notes"})
    );
    let surfaces = status(&shell, cx, "core.surfaces");
    let listed = |id: &str| {
        surfaces
            .as_array()
            .expect("the surfaces")
            .iter()
            .find(|surface| surface["surface"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("core.surfaces lists {id}"))
    };
    assert_eq!(
        [&listed(DIALOG)["kind"], &listed(DIALOG)["dialog"]],
        [&json!("dialog"), &json!({"name": "edit", "opener": "a1"})]
    );
    assert_eq!(listed("a1")["dialog"], Value::Null);
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            ("b1", 2),
            open,
            json!({"name": "edit"})
        ),
        Err("view call runtime.dialog.open: the window shows the dialog edit of notes".to_string())
    );
    let close = "runtime.dialog.close";
    assert_eq!(
        call(&shell, cx, &record, ("a1", 3), close, json!({"result": 1})),
        Err("view call runtime.dialog.close is served only to a dialog".to_string())
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (DIALOG, 1),
            close,
            json!({"result": {"ok": true}})
        ),
        Ok(Value::Null)
    );
    assert_eq!(reply(&record, "a1", 1), Some(Ok(json!({"ok": true}))));
    assert_eq!(
        dialog_entry(&record),
        None,
        "the close removes the dialog surface"
    );
    assert_eq!(status(&shell, cx, "core.modal"), Value::Null);
}

/// An open names a dialog that the plugin of the view declares with an object `{name, params?}`, and a close takes an object
/// `{result?}`; a close without result answers null.
#[test]
fn a_dialog_call_of_another_form_or_name_is_refused() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let open = "runtime.dialog.open";
    for (id, (params, refusal)) in (1..).zip([
        (
            json!("edit"),
            "view call runtime.dialog.open requires an object",
        ),
        (
            json!({"name": ""}),
            "view call runtime.dialog.open requires a non-empty name",
        ),
        (
            json!({"name": "edit", "other": 1}),
            "view call runtime.dialog.open takes only name and params",
        ),
        (
            json!({"name": "other"}),
            "view call runtime.dialog.open other is not a dialog of notes",
        ),
    ]) {
        assert_eq!(
            call(&shell, cx, &record, ("a1", id), open, params),
            Err(refusal.to_string())
        );
    }
    assert_eq!(dialog_entry(&record), None);
    send(&shell, cx, ("a1", 9), open, json!({"name": "edit"}));
    let entry = dialog_entry(&record).expect("the dialog surface");
    assert_eq!(
        entry["start"]["params"],
        Value::Null,
        "an open without params"
    );
    let close = "runtime.dialog.close";
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (DIALOG, 1),
            close,
            json!({"result": 1, "other": 2})
        ),
        Err("view call runtime.dialog.close takes only result".to_string())
    );
    assert_eq!(
        call(&shell, cx, &record, (DIALOG, 2), close, json!({})),
        Ok(Value::Null)
    );
    assert_eq!(reply(&record, "a1", 9), Some(Ok(Value::Null)));
}

/// Every end of the open call other than its reply removes the dialog: the cancel of the call, which answers cancelled, the end of
/// the opener view, the close of the opener surface, and the stop of the dialog view, whose reason the open call fails with and the
/// error display shows at `dialog <plugin> <name>`.
#[test]
fn every_end_of_the_open_call_removes_the_dialog() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let open = "runtime.dialog.open";
    let opened = |shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64| {
        send(shell, cx, ("a1", id), open, json!({"name": "edit"}));
        assert!(dialog_entry(&record).is_some(), "open {id}");
    };
    opened(&shell, cx, 1);
    cancel(&shell, cx, "a1", 1);
    assert_eq!(reply(&record, "a1", 1), Some(Err("cancelled".to_string())));
    assert_eq!(dialog_entry(&record), None, "a cancel removes the dialog");

    opened(&shell, cx, 2);
    let ended = json!({"surface": "a1", "generation": 2});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_ended(&ended, cx)));
    settle(cx);
    assert_eq!(
        dialog_entry(&record),
        None,
        "the end of the opener removes the dialog"
    );

    opened(&shell, cx, 3);
    let reason = "the view failed 4 times within 300 seconds and is created again when its dialog is opened again";
    let stopped = json!({"surface": DIALOG, "plugin": "notes", "reason": reason});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_stopped(&stopped, cx)));
    settle(cx);
    assert_eq!(reply(&record, "a1", 3), Some(Err(reason.to_string())));
    assert_eq!(
        dialog_entry(&record),
        None,
        "a stopped dialog view is removed"
    );
    let shown = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .any(|failure| failure.place == "dialog notes edit" && failure.text == reason)
    });
    assert!(shown, "the error display shows the stop of the dialog");

    opened(&shell, cx, 4);
    let closed = call(
        &shell,
        cx,
        &record,
        ("b1", 5),
        "core.layout.close",
        json!({"tab": "a1"}),
    );
    assert!(closed.is_ok(), "{closed:?}");
    settle(cx);
    assert_eq!(
        dialog_entry(&record),
        None,
        "the close of the opener surface removes the dialog"
    );
}

/// The shown modal is a dialog surface for the host ([presentations](../../../docs/spec/plugins.md#presentations)): the placement
/// holds its view in the seat of a dialog in the layer 30, with the composition of a tab of its plugin and the start value `dialog`
/// `{name: "@modal", opener}`; `core.surfaces` lists it with the kind `modal`, the title that its view reports is the title of
/// `core.modals`, `tab.params` is refused, and the close of its view ends the modal and removes its surface.
#[test]
fn the_shown_modal_is_placed_as_a_dialog_surface() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let opened = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "a", "plugin": "notes", "presentation": "modal"}),
    );
    assert_eq!(opened, Ok(json!({"card": null, "tab": MODAL})));
    let request = placed(&record);
    let top = request["titlebar"].as_f64().expect("the title bar");
    let viewport = &request["viewport"];
    let entry = entry_of(&record, MODAL).expect("the modal in the placement");
    assert_eq!(
        [
            &entry["layer"],
            &entry["x"],
            &entry["y"],
            &entry["w"],
            &entry["h"],
            &entry["dim"],
            &entry["plugin"],
            &entry["composition"],
        ],
        [
            &json!(30),
            &json!(0.),
            &json!(top),
            &viewport["width"],
            &json!(viewport["height"].as_f64().expect("the height") - top),
            &json!(false),
            &json!("notes"),
            &json!({"kind": "view", "page": "index.html"}),
        ]
    );
    let start = &entry["start"];
    for (member, value) in [
        ("params", Value::Null),
        ("origin", json!({"directory": null})),
        ("project", json!({"id": "p", "root": "/projects/p"})),
        ("section", Value::Null),
        ("dialog", json!({"name": "@modal", "opener": "core"})),
        ("icon", Value::Null),
        ("diagnostics", Value::Null),
    ] {
        assert_eq!(start[member], value, "start {member}");
    }
    let surfaces = status(&shell, cx, "core.surfaces");
    let listed = surfaces
        .as_array()
        .expect("the surfaces")
        .iter()
        .find(|surface| surface["surface"] == MODAL)
        .cloned()
        .expect("core.surfaces lists the modal");
    assert_eq!(
        [&listed["kind"], &listed["dialog"]],
        [
            &json!("modal"),
            &json!({"name": "@modal", "opener": "core"})
        ]
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (MODAL, 1),
            "tab.title",
            json!("Sign in")
        ),
        Ok(Value::Null)
    );
    assert_eq!(status(&shell, cx, "core.modals")[0]["title"], "Sign in");
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (MODAL, 2),
            "tab.params",
            json!({"params": {}})
        ),
        Err("view call tab.params is served to a tab only".to_string())
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            ("a1", 1),
            "runtime.dialog.open",
            json!({"name": "edit"})
        ),
        Err(
            "view call runtime.dialog.open: the window shows the dialog @modal of notes"
                .to_string()
        )
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (MODAL, 3),
            "runtime.dialog.close",
            json!({"result": 1})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        entry_of(&record, MODAL),
        None,
        "the close removes the modal"
    );
    assert_eq!(status(&shell, cx, "core.modals"), json!([]));
}

/// A modal waits while a dialog is open and is placed when the dialog ends; `core.modal.close` removes its surface, and a modal
/// whose view stopped its restarts ends with the reason at `dialog <plugin> @modal`.
#[test]
fn a_modal_is_placed_when_the_dialog_before_it_ends() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    send(
        &shell,
        cx,
        ("a1", 1),
        "runtime.dialog.open",
        json!({"name": "edit"}),
    );
    let modal = json!({"card": "a", "plugin": "notes", "presentation": "modal"});
    assert_eq!(
        answer(&shell, cx, "core.layout.open", modal.clone()),
        Ok(json!({"card": null, "tab": MODAL}))
    );
    assert!(dialog_entry(&record).is_some(), "the dialog stays");
    assert_eq!(entry_of(&record, MODAL), None, "the modal waits");
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (DIALOG, 1),
            "runtime.dialog.close",
            json!({})
        ),
        Ok(Value::Null)
    );
    assert!(
        entry_of(&record, MODAL).is_some(),
        "the modal shows after the dialog"
    );
    assert_eq!(
        answer(&shell, cx, "core.modal.close", json!({"tab": MODAL})),
        Ok(json!({"closed": true}))
    );
    assert_eq!(
        entry_of(&record, MODAL),
        None,
        "the close removes the modal"
    );

    let second = "dialog/main/notes/@modal-2";
    assert_eq!(
        answer(&shell, cx, "core.layout.open", modal),
        Ok(json!({"card": null, "tab": second}))
    );
    assert!(
        entry_of(&record, second).is_some(),
        "the second modal shows"
    );
    let reason = "the view failed 4 times within 300 seconds";
    let stopped = json!({"surface": second, "plugin": "notes", "reason": reason});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_stopped(&stopped, cx)));
    settle(cx);
    assert_eq!(entry_of(&record, second), None, "a stopped modal ends");
    assert_eq!(status(&shell, cx, "core.modals"), json!([]));
    let shown = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .any(|failure| failure.place == "dialog notes @modal" && failure.text == reason)
    });
    assert!(shown, "the error display shows the stop of the modal");
}

/// element returns the first element of the name name that the last frame of binder laid out.
fn element(binder: &Binder, name: &str) -> soksak_workbench_gpuikit::binder::Element {
    binder
        .tree()
        .into_iter()
        .find(|element| element.name == name && element.bounds.is_some())
        .unwrap_or_else(|| panic!("the frame lays out {name}"))
}

/// While a dialog surface is open every element of the workbench is inert, `element.act` on it returns 1010 and a press on the title
/// bar runs nothing, while the close control of an error toast stays operable; the workbench opens none of its modals, the debug
/// view, the settings tab and the menus, with the refusal of the dialog ([dialogs](../../../docs/spec/plugins.md#dialogs)).
#[test]
fn an_open_dialog_makes_the_workbench_inert_and_refuses_its_modals() {
    let mut app = TestAppContext::single();
    let mut failed = model();
    failed.fail("workbench", "the error of the window".to_string());
    let (shell, cx, _record, binder) = open_model(&mut app, failed);
    assert!(!element(&binder, "core.chrome.notices").inert);
    send(
        &shell,
        cx,
        ("a1", 1),
        "runtime.dialog.open",
        json!({"name": "edit"}),
    );
    let bell = element(&binder, "core.chrome.notices");
    assert!(bell.inert, "the bell of the title bar is behind the dialog");
    assert!(
        !element(&binder, "core.notices.close").inert,
        "the close control of an error toast lies above the dialog"
    );
    let acted = cx.update(|window, cx| {
        soksak_workbench_gpuikit::registry::answer(
            &binder,
            "element.act",
            &json!({"name": "core.chrome.notices", "action": "click"}),
            window,
            cx,
        )
    });
    assert_eq!(
        acted.map_err(|refusal| (refusal.code, refusal.message)),
        Err((
            1010,
            "element core.chrome.notices is behind the open dialog and takes no action".to_string()
        ))
    );
    let bounds = bell.bounds.expect("the bounds of the bell");
    cx.simulate_click(bounds.center(), gpui_kit::Modifiers::none());
    settle(cx);
    let opened = cx.update(|_, cx| shell.read(cx).model().notices.open);
    assert!(
        !opened,
        "a press on the bell behind the dialog runs nothing"
    );
    let refusal = "the window shows the dialog edit of notes".to_string();
    for (command, params) in [
        ("core.debug.open", json!({})),
        ("core.settings.open", json!({})),
        ("core.plugins.browse", json!({})),
        ("core.plugins.show-updates", json!({})),
        ("core.card.menu", json!({"card": "a", "menu": "add"})),
    ] {
        assert_eq!(
            answer(&shell, cx, command, params),
            Err(refusal.clone()),
            "{command}"
        );
    }
    let model = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        (model.debug.open, model.settings.open)
    });
    assert_eq!(model, (false, false), "no modal of the workbench opened");
}

/// backgrounds returns the argument of each `setDialogBackground` call of the window in order.
fn backgrounds(record: &Record) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, _)| name == "setDialogBackground")
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// The workbench tells the host of the debug view, the dialog that it draws itself, with `setDialogBackground {enabled, radius}`, radius scrim-blur, when it
/// opens and when it closes, so the host blurs the documents and the view of the workbench under it, and tells no dialog surface,
/// which the host derives from the placement ([native modals](../../../docs/spec/native-modals.md)).
#[test]
fn the_debug_view_tells_the_host_of_the_dialog_background() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert!(answer(&shell, cx, "core.debug.open", json!({})).is_ok());
    assert_eq!(
        backgrounds(&record),
        vec![json!({"enabled": true, "radius": 3.})]
    );
    assert!(answer(&shell, cx, "core.debug.close", json!({})).is_ok());
    assert_eq!(
        backgrounds(&record),
        vec![
            json!({"enabled": true, "radius": 3.}),
            json!({"enabled": false, "radius": 3.})
        ]
    );
    send(
        &shell,
        cx,
        ("a1", 1),
        "runtime.dialog.open",
        json!({"name": "edit"}),
    );
    assert!(dialog_entry(&record).is_some(), "the dialog is placed");
    assert_eq!(
        backgrounds(&record).len(),
        2,
        "a dialog surface is not told"
    );
}

/// sample returns a value that the schema takes: its first enum value, or a value of its first type, an object holding each required
/// member.
fn sample(schema: &Value) -> Value {
    if let Some(first) = schema["enum"].as_array().and_then(|values| values.first()) {
        return first.clone();
    }
    let kind = match &schema["type"] {
        Value::Array(kinds) => kinds.first().cloned().unwrap_or(Value::Null),
        kind => kind.clone(),
    };
    match kind.as_str() {
        Some("object") => Value::Object(
            schema["required"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|member| (member.to_string(), sample(&schema["properties"][member])))
                .collect(),
        ),
        Some("array") => json!([]),
        Some("string") => json!("x"),
        Some("number" | "integer") => json!(0),
        Some("boolean") => json!(false),
        _ => Value::Null,
    }
}

/// Every command whose declaration carries `inert` and that the window runs is refused while a dialog is open, after the check of its
/// params, with the refusal of the dialog ([dialogs](../../../docs/spec/plugins.md#dialogs)); the test reads the marked commands from
/// the declaration, so a command that gains the mark is in it.
// contract: dialog.inert-commands-refused
#[test]
fn every_inert_command_is_refused_while_a_dialog_is_open() {
    let mut app = TestAppContext::single();
    let (shell, cx, _record) = open(&mut app);
    let marked: Vec<(String, Value)> = declarations()
        .entries("commands")
        .iter()
        .filter(|entry| entry["inert"] == true)
        .filter_map(|entry| Some((entry["name"].as_str()?.to_string(), entry["params"].clone())))
        .collect();
    for name in [
        "core.settings.open",
        "core.settings-tab.nav",
        "core.plugins.browse",
        "core.plugins.show-updates",
        "core.debug.open",
        "core.card.menu",
    ] {
        assert!(
            marked.iter().any(|(marked, _)| marked == name),
            "{name} is marked inert"
        );
    }
    send(
        &shell,
        cx,
        ("a1", 1),
        "runtime.dialog.open",
        json!({"name": "edit"}),
    );
    let refusal = "the window shows the dialog edit of notes".to_string();
    // A declared command that the window does not run is a gap of its own, which it answers as unregistered.
    for (name, params) in marked.iter().filter(|(name, _)| runner(name).is_some()) {
        assert_eq!(
            answer(&shell, cx, name, sample(params)),
            Err(refusal.clone()),
            "{name}"
        );
    }
    assert_eq!(
        answer(&shell, cx, "core.settings-tab.nav", json!({"unknown": 1})),
        Err("command core.settings-tab.nav: unknown parameter unknown".to_string()),
        "the params are checked before the refusal"
    );
    let model = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        (model.debug.open, model.settings.open, model.notices.open)
    });
    assert_eq!(
        model,
        (false, false, false),
        "no presentation of the workbench opened"
    );
}

/// view_snapshot returns the answer of a view to the forward of `exposure.snapshot`: one item of the element notes.editor, which the
/// view does not know to be inert.
fn view_snapshot() -> Value {
    json!({"status": [], "commands": [], "element": [{"name": "notes.editor", "items": [
        {"index": 0, "rect": {"x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0}, "inert": false},
    ]}]})
}

/// request sends the exposure request id with method and params to the window, draws the frames that follow it, and returns the
/// reply that the window sent for it through `exposureReply`.
fn request(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    (id, method): (u64, &str),
    params: Value,
) -> Value {
    let request = json!({"id": id, "method": method, "params": params});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    settle(cx);
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, _)| name == "exposureReply")
        .find_map(|(_, sent)| {
            let reply: Value = serde_json::from_str(sent.as_str()?).ok()?;
            (reply["id"] == json!(id)).then_some(reply)
        })
        .unwrap_or_else(|| panic!("no reply to the request {id}"))
}

/// While a dialog is open the document of another view is behind it: the items of that view are inert in `exposure.snapshot`, and
/// `element.act` on its element is refused with 1010 and the text of the page before the window forwards it to the view
/// ([methods](../../../docs/spec/exposure.md#methods), [dialogs](../../../docs/spec/plugins.md#dialogs)).
#[test]
fn the_items_of_another_view_are_inert_behind_the_dialog() {
    let mut app = TestAppContext::single();
    let mut registered = model();
    registered.registrations = vec![Registration {
        surface: "a1".into(),
        generation: 2,
        kind: "element".into(),
        name: "notes.editor".into(),
    }];
    let (shell, cx, record, _) = open_model(&mut app, registered);
    let inert =
        |reply: &Value| reply["result"]["groups"][0]["element"][0]["items"][0]["inert"].clone();
    let before = request(
        &shell,
        cx,
        &record,
        (7, "exposure.snapshot"),
        json!({"surface": "a1"}),
    );
    assert_eq!(inert(&before), json!(false), "{before}");
    send(
        &shell,
        cx,
        ("a1", 1),
        "runtime.dialog.open",
        json!({"name": "edit"}),
    );
    let after = request(
        &shell,
        cx,
        &record,
        (8, "exposure.snapshot"),
        json!({"surface": "a1"}),
    );
    assert_eq!(inert(&after), json!(true), "{after}");
    let acted = request(
        &shell,
        cx,
        &record,
        (9, "element.act"),
        json!({"name": "notes.editor", "action": "click"}),
    );
    assert_eq!(
        acted["error"],
        json!({"code": 1010, "message": "element notes.editor is behind the open dialog and takes no action"})
    );
    let forwarded = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .any(|(name, argument)| name == "exposureForward" && argument["method"] == "element.act");
    assert!(!forwarded, "the act reached the view behind the dialog");
}

/// The view of a modal reads and writes the tab state under the surface id of the modal while its plugin declares `surface.unload`,
/// the place of the modal starts the new tab with the state that the view wrote last, and the end of the modal removes its entry
/// ([presentations](../../../docs/spec/plugins.md#presentations)).
#[test]
fn the_view_of_a_modal_keeps_its_tab_state_and_its_place_carries_it() {
    let mut app = TestAppContext::single();
    let declaring = model_of(json!({
        "composition": {"kind": "view", "page": "index.html"}, "presentations": ["tab", "modal"],
        "unload": {"format": 1, "maxBytes": 256},
    }));
    let (shell, cx, record, _) = open_model(&mut app, declaring);
    let opened = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "a", "plugin": "notes", "presentation": "modal"}),
    );
    assert_eq!(opened, Ok(json!({"card": null, "tab": MODAL})));
    let state = json!({"address": "https://example.test/"});
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (MODAL, 1),
            "tab.state.read",
            Value::Null
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (MODAL, 2),
            "tab.state.write",
            state.clone()
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        call(
            &shell,
            cx,
            &record,
            (MODAL, 3),
            "tab.state.read",
            Value::Null
        ),
        Ok(state.clone())
    );
    let placed = answer(&shell, cx, "core.modal.place", json!({"tab": MODAL})).expect("the place");
    let tab = placed["tab"].as_str().expect("the new tab").to_string();
    let mut stored = |key: &str| {
        cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .tab_states
                .state(key)
                .map(|state| state.cloned())
        })
    };
    assert_eq!(
        stored(&tab),
        Ok(Some(json!({"format": 1, "value": state}))),
        "the new tab starts with the state of the modal"
    );
    assert_eq!(
        stored(MODAL),
        Ok(None),
        "the end of the modal removes its entry"
    );
}
