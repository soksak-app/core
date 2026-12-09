//! The calls of the views of a window: the event `view-call` that the host forwards, the route of each command, the call
//! `tab.params` and the argument of `viewReply` ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    registry::{FAILED, Refusal},
    shell::{Model, Project},
    view_calls::{
        Call, Incoming, Native, Registration, Route, changed, directory, menu_point, modified,
        native, native_on, not_served, read, registration, reply, route, tab_text,
    },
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
    assert_eq!(route("tab.modified"), Route::TabModified);
    assert_eq!(route("tab.focus"), Route::TabFocus);
    assert_eq!(route("tab.directory"), Route::TabDirectory);
    assert_eq!(
        route("runtime.theme"),
        Route::Refused("view call runtime.theme is not served".to_string())
    );
    assert_eq!(
        route("runtime.log.levels"),
        Route::Refused("view call runtime.log.levels is not served".to_string())
    );
    assert_eq!(route("runtime.data.get"), Route::RuntimeDataGet);
    assert_eq!(route("runtime.data.replace"), Route::RuntimeDataReplace);
    assert_eq!(route("runtime.data.on"), Route::RuntimeDataOn);
    assert_eq!(route("runtime.native.call"), Route::RuntimeNativeCall);
    assert_eq!(route("runtime.native.on"), Route::RuntimeNativeOn);
    assert_eq!(route("runtime.status.watch"), Route::RuntimeStatusWatch);
    assert_eq!(route("runtime.status.unwatch"), Route::RuntimeStatusUnwatch);
    assert_eq!(route("tab.state.read"), Route::TabStateRead);
    assert_eq!(route("tab.state.write"), Route::TabStateWrite);
    assert_eq!(route("overlay.state.read"), Route::OverlayStateRead);
    assert_eq!(route("overlay.state.write"), Route::OverlayStateWrite);
    assert_eq!(route("surface.menu"), Route::SurfaceMenu);
    assert_eq!(route("tab.title"), Route::TabTitle);
    assert_eq!(route("tab.footer"), Route::TabFooter);
    assert_eq!(route("tab.notify"), Route::TabNotify);
    assert_eq!(route("tab.progress"), Route::TabProgress);
    assert_eq!(route("tab.done"), Route::TabDone);
    assert_eq!(route("page.notify"), Route::PageNotify);
    assert_eq!(route("page.progress"), Route::PageProgress);
    assert_eq!(route("page.done"), Route::PageDone);
    // A row without a handler and a call that no row names are refused with the one text of an unrouted call.
    for command in ["runtime.dialog.open", "probe.unrouted"] {
        assert_eq!(
            route(command),
            Route::Refused(format!("view call {command} is not routed")),
            "{command}"
        );
    }
}

/// `surface.menu` takes the point of a right click as two finite numbers `{x, y}`
/// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_surface_menu_point_is_two_finite_numbers() {
    assert_eq!(menu_point(&json!({"x": 10, "y": 2.5})), Ok((10., 2.5)));
    for params in [json!({"x": "a", "y": 20}), json!({"x": 1}), Value::Null] {
        assert_eq!(
            menu_point(&params),
            Err("view call surface.menu requires x and y as finite numbers".to_string()),
            "{params}"
        );
    }
}

/// `tab.directory` takes an absolute path, which the surface of the tab reports as its working directory, or null, which clears it;
/// any other value is refused with the text of the tab reports ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_directory_report_is_an_absolute_path_or_null() {
    assert_eq!(
        directory(&json!("/work/inbox")),
        Ok(Some("/work/inbox".to_string()))
    );
    assert_eq!(directory(&Value::Null), Ok(None));
    for refused in [json!("relative"), json!(""), json!(7)] {
        assert_eq!(
            directory(&refused),
            Err("a tab directory must be an absolute path".to_string()),
            "{refused}"
        );
    }
}

/// `tab.modified` takes true or false as its params, as the surface context entry takes its value
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_modified_report_is_true_or_false() {
    assert_eq!(modified(&json!(true)), Ok(true));
    assert_eq!(modified(&json!(false)), Ok(false));
    assert_eq!(
        modified(&Value::Null),
        Err("view call tab.modified requires true or false, not null".to_string())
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
        (
            json!({"name": "exposureReply", "payload": {"id": 4}}),
            "view call exposureReply requires {id, result} or {id, error: {code, message}}, not {\"id\":4}",
        ),
        (
            json!({"name": "exposureReply", "payload": {"id": 4, "result": 1, "error": {"code": 1, "message": "x"}}}),
            "view call exposureReply requires {id, result} or {id, error: {code, message}}, not {\"id\":4,\"result\":1,\"error\":{\"code\":1,\"message\":\"x\"}}",
        ),
        (
            json!({"name": "exposureReply", "payload": {"id": 4, "error": {"code": "x", "message": "x"}}}),
            "view call exposureReply requires {id, result} or {id, error: {code, message}}, not {\"id\":4,\"error\":{\"code\":\"x\",\"message\":\"x\"}}",
        ),
        (
            json!({"name": "changed", "payload": {"name": "notes.state", "value": 1, "version": 0}}),
            "view call changed requires a non-empty name, a value and a positive integer version",
        ),
        (
            json!({"name": "changed", "payload": {"name": "notes.state", "version": 1}}),
            "view call changed requires a non-empty name, a value and a positive integer version",
        ),
        (
            json!({"name": "changed", "payload": {"name": "", "value": 1, "version": 1}}),
            "view call changed requires a non-empty name, a value and a positive integer version",
        ),
    ] {
        assert_eq!(
            native(&call("runtime.native.call", params.clone())),
            Err(error.to_string()),
            "{params}"
        );
    }
}

/// A service presents nothing: the view calls that present and the registration of an element are refused to it, and its
/// registrations of commands and statuses stand ([services](../../../docs/spec/plugins.md#services)).
// contract: service.refuses-presentation
#[test]
fn a_service_is_refused_the_calls_that_present_and_registers_its_commands_and_statuses() {
    for command in [
        "tab.title",
        "tab.params",
        "tab.state.read",
        "surface.menu",
        "runtime.dialog.open",
    ] {
        assert_eq!(
            not_served("service/main/notes", command),
            Some(format!("view call {command} is not served to a service")),
            "{command}"
        );
        assert_eq!(not_served("a1", command), None, "{command} of a tab");
    }
    for command in [
        "core.layout.open",
        "runtime.data.get",
        "runtime.native.call",
    ] {
        assert_eq!(not_served("service/main/notes", command), None, "{command}");
    }
    let declarations = json!({
        "status": [{"name": "notes.state"}],
        "commands": [{"name": "core.surface.hit"}],
        "element": [{"name": "notes.editor"}],
    });
    let mut service = call(
        "runtime.native.call",
        json!({"name": "registered", "payload": {"kind": "element", "name": "notes.editor"}}),
    );
    service.surface = "service/main/notes".to_string();
    assert_eq!(
        registration(&service, &declarations),
        Err("view call registered element notes.editor is not served to a service".to_string())
    );
    for (kind, name) in [("status", "notes.state"), ("command", "core.surface.hit")] {
        service.params = json!({"name": "registered", "payload": {"kind": kind, "name": name}});
        assert_eq!(
            registration(&service, &declarations),
            Ok(Registration {
                surface: "service/main/notes".to_string(),
                generation: 3,
                kind: kind.to_string(),
                name: name.to_string(),
            })
        );
    }
}

/// A tab overlay is refused the calls that present a tab, `tab.*` with `tab.state.*`, `surface.menu` and `runtime.dialog.open`, and
/// registers its elements as a tab does ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[test]
fn a_tab_overlay_is_refused_the_calls_that_present_a_tab_and_registers_its_elements() {
    let overlay = "overlay/a1/lens.gui";
    for command in [
        "tab.title",
        "tab.params",
        "tab.state.read",
        "tab.state.write",
        "surface.menu",
        "runtime.dialog.open",
    ] {
        assert_eq!(
            not_served(overlay, command),
            Some(format!(
                "view call {command} is not served to a tab overlay"
            )),
            "{command}"
        );
    }
    for command in [
        "core.layout.open",
        "runtime.native.call",
        "overlay.state.read",
    ] {
        assert_eq!(not_served(overlay, command), None, "{command}");
    }
    let declarations = json!({"status": [], "commands": [], "element": [{"name": "lens.view"}]});
    let mut element = call(
        "runtime.native.call",
        json!({"name": "registered", "payload": {"kind": "element", "name": "lens.view"}}),
    );
    element.surface = overlay.to_string();
    assert_eq!(
        registration(&element, &declarations),
        Ok(Registration {
            surface: overlay.to_string(),
            generation: 3,
            kind: "element".to_string(),
            name: "lens.view".to_string(),
        })
    );
}

/// A view replies to a request of the exposure and sends a value of its status through `runtime.native.call`; each becomes the
/// argument of its host call with the surface of the view ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
#[test]
fn a_reply_and_a_value_of_a_view_carry_the_surface_of_the_view() {
    let native_call = |name: &str, payload: Value| {
        native(&call(
            "runtime.native.call",
            json!({"name": name, "payload": payload}),
        ))
    };
    assert_eq!(
        native_call(
            "registered",
            json!({"kind": "status", "name": "notes.state"})
        ),
        Ok(Native::Registered)
    );
    let text = |native: Result<Native, String>| -> Value {
        match native {
            Ok(Native::Reply(Value::String(text))) => {
                serde_json::from_str(&text).expect("the reply is JSON text")
            }
            other => panic!("no reply: {other:?}"),
        }
    };
    assert_eq!(
        text(native_call(
            "exposureReply",
            json!({"id": 4, "result": {"a": 1}})
        )),
        json!({"id": 4, "surface": "a1", "result": {"a": 1}})
    );
    assert_eq!(
        text(native_call(
            "exposureReply",
            json!({"id": 4, "result": null})
        )),
        json!({"id": 4, "surface": "a1", "result": null})
    );
    assert_eq!(
        text(native_call(
            "exposureReply",
            json!({"id": 5, "error": {"code": 1002, "message": "no"}})
        )),
        json!({"id": 5, "surface": "a1", "error": {"code": 1002, "message": "no"}})
    );
    assert_eq!(
        native_call(
            "changed",
            json!({"name": "notes.state", "value": {"b": [1]}, "version": 3})
        ),
        Ok(Native::Changed {
            name: "notes.state".to_string(),
            value: json!({"b": [1]}),
            version: 3,
        })
    );
    assert_eq!(
        changed("a1", "notes.state", &json!({"b": [1]})),
        json!({"name": "notes.state", "surface": "a1", "value": "{\"b\":[1]}"})
    );
}

/// A view subscribes to the requests of the exposure through `runtime.native.on`; the events of the regions are not implemented,
/// and another event is not served.
#[test]
fn a_view_subscribes_to_the_requests_of_the_exposure_and_to_no_other_host_event() {
    assert_eq!(native_on(&json!({"name": "exposure-request"})), Ok(()));
    assert_eq!(
        native_on(&json!({"name": "document-state"})),
        Err(
            "view call runtime.native.on document-state is not implemented in the gpuikit workbench"
                .to_string()
        )
    );
    assert_eq!(
        native_on(&json!({"name": "status"})),
        Err("native event status is not served".to_string())
    );
    assert_eq!(
        native_on(&json!({})),
        Err("view call runtime.native.on requires a non-empty name".to_string())
    );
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

/// `tab.title` takes a text of 1 to 256 characters and `tab.footer` a text of 1 to 1024 characters, each without control characters,
/// or null, which removes it, and refuses another value with the text of its surface context entry
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_tab_title_and_a_tab_footer_are_a_short_text_or_null() {
    assert_eq!(
        tab_text("tab.title", &json!("notes")),
        Ok(Some("notes".to_string()))
    );
    assert_eq!(
        tab_text("tab.footer", &json!("/a")),
        Ok(Some("/a".to_string()))
    );
    assert_eq!(tab_text("tab.title", &Value::Null), Ok(None));
    assert_eq!(tab_text("tab.footer", &Value::Null), Ok(None));
    let title = "a tab title must be 1 to 256 characters without control characters";
    let footer = "a tab footer must be 1 to 1024 characters without control characters";
    for value in [json!(""), json!("a\u{7}"), json!("x".repeat(257)), json!(1)] {
        assert_eq!(
            tab_text("tab.title", &value),
            Err(title.to_string()),
            "{value}"
        );
    }
    assert_eq!(
        tab_text("tab.footer", &json!("x".repeat(1024))),
        Ok(Some("x".repeat(1024)))
    );
    for value in [json!(""), json!("a\n"), json!("x".repeat(1025)), json!([])] {
        assert_eq!(
            tab_text("tab.footer", &value),
            Err(footer.to_string()),
            "{value}"
        );
    }
}

/// `core.grid` reports the title that the view of a tab reported as its `label`, its footer text as `footer`, and the footer text
/// of the active tab of a card as the `status` of the card, with no other text ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn the_grid_reports_the_title_and_the_footer_of_a_tab() {
    let mut model = model();
    let grid = |model: &Model| {
        let grid = soksak_workbench_gpuikit::cards::grid(
            model,
            &soksak_workbench_gpuikit::binder::Binder::default(),
            None,
        )
        .expect("the grid");
        let card = grid["cards"][0].clone();
        (
            card["tabs"][0]["label"].clone(),
            card["tabs"][0]["footer"].clone(),
            card["status"].clone(),
        )
    };
    assert_eq!(grid(&model), (Value::Null, Value::Null, json!("")));
    model.set_label("a1", Some("Draft".to_string()));
    model.set_footer("a1", Some("/projects/p".to_string()));
    assert_eq!(
        grid(&model),
        (json!("Draft"), json!("/projects/p"), json!("/projects/p"))
    );
    model.set_label("a1", None);
    model.set_footer("a1", None);
    assert_eq!(grid(&model), (Value::Null, Value::Null, json!("")));
}
