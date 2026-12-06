//! The calls of the views of a window: the event `view-call` that the host forwards, the route of each command, the call
//! `tab.params` and the argument of `viewReply` ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    registry::{FAILED, Refusal},
    shell::{Model, Project},
    view_calls::{Call, Incoming, Registration, Route, read, registration, reply, route},
};

fn call(command: &str, params: Value) -> Call {
    Call {
        surface: "a1".to_string(),
        plugin: "notes".to_string(),
        generation: 3,
        id: 7,
        command: command.to_string(),
        params,
        cids: None,
    }
}

#[test]
fn a_view_call_event_reads_as_a_call_or_a_cancel_and_another_form_is_refused() {
    assert_eq!(
        read(
            &json!({"surface": "a1", "plugin": "notes", "generation": 3, "id": 7,
            "command": "tab.params", "params": {"params": null}})
        ),
        Ok(Incoming::Call(call("tab.params", json!({"params": null}))))
    );
    assert_eq!(
        read(
            &json!({"surface": "a1", "plugin": "notes", "generation": 3, "id": 7, "cancel": true})
        ),
        Ok(Incoming::Cancel {
            surface: "a1".to_string(),
            id: 7
        })
    );
    for refused in [
        json!({"surface": "a1", "plugin": "notes", "generation": 3, "id": 7, "command": ""}),
        json!({"surface": "a1", "plugin": "notes", "generation": 3, "id": 7, "cancel": false}),
        json!({"surface": "a1", "plugin": "notes", "generation": 3, "id": 7, "command": "x", "cancel": true}),
    ] {
        let read = read(&refused);
        assert!(
            read.as_ref()
                .is_err_and(|error| error.contains("a call names a non-empty command")),
            "{refused}: {read:?}"
        );
    }
    let unknown =
        read(&json!({"surface": "a1", "plugin": "notes", "generation": 3, "id": 7, "other": 1}));
    assert!(
        unknown
            .as_ref()
            .is_err_and(|error| error.contains("unknown field `other`")),
        "{unknown:?}"
    );
}

#[test]
fn a_core_command_runs_and_the_calls_that_no_host_serves_are_refused() {
    assert_eq!(route("core.layout.open"), Route::Command);
    assert_eq!(route("tab.params"), Route::TabParams);
    assert_eq!(
        route("runtime.theme"),
        Route::Refused("view call runtime.theme is not served".to_string())
    );
    assert_eq!(
        route("runtime.log.levels"),
        Route::Refused("view call runtime.log.levels is not served".to_string())
    );
    assert_eq!(route("runtime.data.get"), Route::Data);
    assert_eq!(route("runtime.data.replace"), Route::Data);
    assert_eq!(route("runtime.data.on"), Route::DataOn);
    assert_eq!(route("runtime.native.call"), Route::Native);
    assert_eq!(
        route("tab.state.read"),
        Route::Refused(
            "view call tab.state.read is not implemented in the gpuikit workbench".to_string()
        )
    );
}

#[test]
fn a_registration_names_a_declared_entry_of_its_view_and_other_native_calls_are_refused() {
    let declarations = json!({
        "status": [{"name": "notes.state"}],
        "commands": [{"name": "notes.save"}, {"name": "core.surface.hit"}],
        "element": [{"name": "notes.editor"}],
    });
    let registered = |payload: Value| {
        registration(
            &call(
                "runtime.native.call",
                json!({"name": "registered", "payload": payload}),
            ),
            &declarations,
        )
    };
    for (kind, name) in [
        ("status", "notes.state"),
        ("element", "notes.editor"),
        ("command", "core.surface.hit"),
    ] {
        assert_eq!(
            registered(json!({"kind": kind, "name": name})),
            Ok(Registration {
                surface: "a1".to_string(),
                generation: 3,
                kind: kind.to_string(),
                name: name.to_string(),
            })
        );
    }
    for (payload, error) in [
        (
            json!({"kind": "status"}),
            "view call registered requires {kind, name} as texts, not {\"kind\":\"status\"}",
        ),
        (
            json!({"kind": "panel", "name": "notes.state"}),
            "unknown exposure kind panel",
        ),
        (
            json!({"kind": "command", "name": "notes.save"}),
            "view call registered: command notes.save is registered through runtime.command.register",
        ),
        (
            json!({"kind": "status", "name": "notes.other"}),
            "view call registered: status notes.other is not declared for notes",
        ),
    ] {
        assert_eq!(
            registered(payload.clone()),
            Err(error.to_string()),
            "{payload}"
        );
    }
    for (params, error) in [
        (
            json!({}),
            "view call runtime.native.call requires a non-empty name",
        ),
        (
            json!({"name": "compositionPlace", "payload": {}}),
            "view call runtime.native.call compositionPlace is not served: a view operates its regions through its composition",
        ),
        (
            json!({"name": "documentLoad", "payload": {}}),
            "view call runtime.native.call documentLoad is not served: a view operates its regions through its composition",
        ),
        (
            json!({"name": "clipboardRead", "payload": {}}),
            "view call runtime.native.call clipboardRead is not implemented in the gpuikit workbench",
        ),
    ] {
        assert_eq!(
            registration(&call("runtime.native.call", params.clone()), &declarations),
            Err(error.to_string()),
            "{params}"
        );
    }
}

#[test]
fn a_reply_carries_the_start_the_surface_the_generation_and_the_id_of_its_call() {
    let asked = call("tab.params", Value::Null);
    assert_eq!(
        reply("s-1", &asked, &Ok(Value::Null)),
        json!({"page": "s-1", "surface": "a1", "generation": 3, "id": 7, "result": null})
    );
    let refused = Refusal {
        code: FAILED,
        message: "no".to_string(),
    };
    assert_eq!(
        reply("s-1", &asked, &Err(refused)),
        json!({"page": "s-1", "surface": "a1", "generation": 3, "id": 7,
            "error": {"code": FAILED, "message": "no"}})
    );
}

/// model returns a window named main that shows the project p, whose active space holds the card a with the tab a1 of notes with
/// the params {"file": "a.md"}, and notes declares the tab params {file}.
fn model() -> Model {
    let notes = json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "params": {"type": "object", "properties": {"file": {"type": "string"}}},
        },
    });
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[notes]).expect("the declared model");
    let state = json!({"root": {"card": "a", "data": {"activeId": "a1", "tabs": [
        {"id": "a1", "plugin": "notes", "title": "a1", "role": null, "origin": {"directory": null}, "params": {"file": "a.md"}},
    ]}}});
    model.projects = vec![Project {
        id: "p".to_string(),
        title: "p".to_string(),
        root: "/projects/p".to_string(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "s1", "layout": {"state": state, "leader": "a", "lastCard": 1}}],
        }),
    }];
    model.open = vec!["p".to_string()];
    model.shown = Some("p".to_string());
    model
}

fn stored_params(model: &Model) -> Option<Value> {
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["data"]["tabs"][0]
        .get("params")
        .cloned()
}

#[test]
fn tab_params_replaces_the_params_of_the_tab_of_the_view_with_the_checks_of_a_tab_open() {
    let mut model = model();
    assert_eq!(
        model.replace_tab_params("a1", &json!({"params": {"file": "b.md"}})),
        Ok(())
    );
    assert_eq!(stored_params(&model), Some(json!({"file": "b.md"})));
    assert_eq!(
        model.replace_tab_params("a1", &json!({"params": {"other": 1}})),
        Err("params do not match notes surface.params: unknown parameter other".to_string())
    );
    assert_eq!(
        model.replace_tab_params("a1", &json!({"params": {"file": 1}})),
        Err("params do not match notes surface.params".to_string())
    );
    assert_eq!(stored_params(&model), Some(json!({"file": "b.md"})));
    assert_eq!(
        model.replace_tab_params("a1", &json!({"params": null})),
        Ok(())
    );
    assert_eq!(stored_params(&model), None, "null removes the params");
    assert_eq!(
        model.replace_tab_params("a1", &json!({"params": {}, "more": 1})),
        Err("view call tab.params takes only params".to_string())
    );
    assert_eq!(
        model.replace_tab_params("a1", &json!([])),
        Err("view call tab.params takes only params".to_string())
    );
    assert_eq!(
        model.replace_tab_params("z9", &json!({"params": null})),
        Err("tab z9 is not in the layout of window main".to_string())
    );
}
