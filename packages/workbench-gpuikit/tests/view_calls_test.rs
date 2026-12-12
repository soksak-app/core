//! The calls of the views of a window: the event `view-call` that the host forwards, the route of each command, the call
//! `tab.params` and the argument of `viewReply` ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    placement::SurfaceKind,
    registry::{FAILED, Refusal},
    shell::{Model, Project},
    view_calls::{
        Call, Incoming, Native, Registration, Route, changed, changed_surface, directory,
        holds_view_entries, menu_point, modified, native, native_on, not_served, read,
        registration, reply, route, spec_tab_call, status_surface, title,
    },
    view_exposure::forward_served,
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
        caller: None,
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
    assert_eq!(route("tab.title"), Route::TabTitle);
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
    assert_eq!(route("runtime.data.get"), Route::Data);
    assert_eq!(route("runtime.data.replace"), Route::Data);
    assert_eq!(route("runtime.data.on"), Route::DataOn);
    assert_eq!(route("runtime.native.call"), Route::Native);
    assert_eq!(route("runtime.native.on"), Route::NativeOn);
    assert_eq!(route("runtime.status.watch"), Route::StatusWatch);
    assert_eq!(route("runtime.status.unwatch"), Route::StatusUnwatch);
    for command in [
        "tab.state.read",
        "tab.state.write",
        "overlay.state.read",
        "overlay.state.write",
    ] {
        assert_eq!(route(command), Route::State, "{command}");
    }
    assert_eq!(route("surface.menu"), Route::SurfaceMenu);
    assert_eq!(route("runtime.dialog.open"), Route::DialogOpen);
    assert_eq!(route("runtime.dialog.close"), Route::DialogClose);
    for command in [
        "runtime.clipboard.read",
        "runtime.clipboard.writeText",
        "runtime.clipboard.persistPNG",
        "runtime.links.open",
        "runtime.program.run",
    ] {
        assert_eq!(route(command), Route::HostCall, "{command}");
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
            SurfaceKind::Tab,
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
            not_served(SurfaceKind::Service, command),
            Some(format!("view call {command} is not served to a service")),
            "{command}"
        );
        assert_eq!(
            not_served(SurfaceKind::Tab, command),
            None,
            "{command} of a tab"
        );
        // A dialog presents, so the kind of its surface refuses none of them; the window refuses a second dialog
        // ([dialogs](../../../docs/spec/plugins.md#dialogs)).
        assert_eq!(
            not_served(SurfaceKind::Dialog, command),
            None,
            "{command} of a dialog"
        );
    }
    for command in [
        "core.layout.open",
        "runtime.data.get",
        "runtime.native.call",
    ] {
        assert_eq!(not_served(SurfaceKind::Service, command), None, "{command}");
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
        registration(&service, SurfaceKind::Service, &declarations),
        Err("view call registered element notes.editor is not served to a service".to_string())
    );
    for (kind, name) in [("status", "notes.state"), ("command", "core.surface.hit")] {
        service.params = json!({"name": "registered", "payload": {"kind": kind, "name": name}});
        assert_eq!(
            registration(&service, SurfaceKind::Service, &declarations),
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
            not_served(SurfaceKind::Overlay, command),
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
        assert_eq!(not_served(SurfaceKind::Overlay, command), None, "{command}");
    }
    let declarations = json!({"status": [], "commands": [], "element": [{"name": "lens.view"}]});
    let mut element = call(
        "runtime.native.call",
        json!({"name": "registered", "payload": {"kind": "element", "name": "lens.view"}}),
    );
    element.surface = overlay.to_string();
    assert_eq!(
        registration(&element, SurfaceKind::Overlay, &declarations),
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

/// A view subscribes to the requests of the exposure and to the events of its regions through `runtime.native.on`, and another
/// event is not served.
#[test]
fn a_view_subscribes_to_the_requests_of_the_exposure_and_the_events_of_its_regions() {
    for name in [
        "exposure-request",
        "document-state",
        "document-message",
        "document-stream",
        "document-capture",
        "image-event",
    ] {
        assert_eq!(
            native_on(&json!({"name": name}), SurfaceKind::Tab),
            Ok(()),
            "{name}"
        );
    }
    assert_eq!(
        native_on(&json!({"name": "status"}), SurfaceKind::Tab),
        Err("native event status is not served".to_string())
    );
    assert_eq!(
        native_on(&json!({}), SurfaceKind::Tab),
        Err("view call runtime.native.on requires a non-empty name".to_string())
    );
}

/// A service subscribes to the view events of the plugin UI protocol, which `ui.on` serves, and every other view is refused them
/// ([messages](../../../docs/spec/plugin-ui.md#messages), SPEC_EVENTS of view-answer.js).
#[test]
fn a_service_subscribes_to_the_view_events_of_the_plugin_ui_protocol() {
    for name in ["ui.mounted", "ui.unmounted", "ui.rows", "ui.scrolled"] {
        assert_eq!(
            native_on(&json!({"name": name}), SurfaceKind::Service),
            Ok(()),
            "{name}"
        );
        for kind in [SurfaceKind::Tab, SurfaceKind::Overlay, SurfaceKind::Dialog] {
            assert_eq!(
                native_on(&json!({"name": name}), kind),
                Err(format!("native event {name} is served only to a service")),
                "{name}"
            );
        }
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

/// `tab.title` takes a text of 1 to 256 characters without control characters, which the tab shows in place of its name, or null,
/// which removes it, and refuses any other value with the text of the page ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn the_title_of_a_tab_is_a_short_text_without_control_characters_or_null() {
    assert_eq!(
        title(&json!("계약 검토")),
        Ok(Some("계약 검토".to_string()))
    );
    assert_eq!(title(&Value::Null), Ok(None));
    let refused =
        Err("a tab title must be 1 to 256 characters without control characters".to_string());
    for value in [
        json!(""),
        json!("a\u{7}b"),
        json!("x".repeat(257)),
        json!(7),
    ] {
        assert_eq!(title(&value), refused, "{value}");
    }
    assert_eq!(title(&json!("x".repeat(256))), Ok(Some("x".repeat(256))));
}

/// A service reads and writes the tab state and replaces the params of a spec surface of its plugin, as the calls of that surface,
/// and registers a status of its plugin on it; another surface is refused, and a tab call without `surface` stays the call of the
/// service ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
// contract: service.serves-its-spec-surfaces
#[test]
fn a_service_serves_the_spec_surfaces_of_its_plugin() {
    let spec = |surface: &str| surface == "tab-spec1";
    let service = |command: &str, params: Value| {
        let mut call = call(command, params);
        call.surface = "service/main/notes".to_string();
        call
    };
    for (command, params, surface, own) in [
        (
            "tab.state.read",
            json!({"surface": "tab-spec1"}),
            "tab-spec1",
            Value::Null,
        ),
        (
            "tab.state.write",
            json!({"surface": "tab-spec1", "state": {"open": 2}}),
            "tab-spec1",
            json!({"open": 2}),
        ),
        (
            "tab.params",
            json!({"surface": "tab-spec1", "params": {"room": "a"}}),
            "tab-spec1",
            json!({"params": {"room": "a"}}),
        ),
    ] {
        let target = spec_tab_call(&service(command, params), spec)
            .unwrap()
            .unwrap();
        assert_eq!(
            (target.surface.as_str(), &target.params),
            (surface, &own),
            "{command}"
        );
    }
    assert_eq!(
        spec_tab_call(&service("tab.state.read", Value::Null), spec),
        Ok(None)
    );
    for (command, params, own) in [
        (
            "tab.title",
            json!({"surface": "tab-spec1", "title": "Room"}),
            json!("Room"),
        ),
        (
            "tab.keep",
            json!({"surface": "tab-spec1", "reason": "busy", "on": true}),
            json!({"reason": "busy", "on": true}),
        ),
        (
            "runtime.data.get",
            json!({"surface": "tab-spec1", "key": "rooms"}),
            json!({"key": "rooms"}),
        ),
        (
            "runtime.data.on",
            json!({"surface": "tab-spec1"}),
            json!({}),
        ),
    ] {
        let target = spec_tab_call(&service(command, params), spec)
            .unwrap()
            .unwrap();
        assert_eq!(
            (target.surface.as_str(), &target.params),
            ("tab-spec1", &own),
            "{command}"
        );
    }
    assert_eq!(
        spec_tab_call(&service("runtime.data.get", json!({"key": "rooms"})), spec),
        Ok(None)
    );
    // The reply of a call for a spec surface goes to the service that called.
    let target = spec_tab_call(
        &service(
            "tab.title",
            json!({"surface": "tab-spec1", "title": "Room"}),
        ),
        spec,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        reply("main", &target, &Ok(Value::Null))["surface"],
        json!("service/main/notes")
    );
    assert_eq!(
        spec_tab_call(&service("tab.title", json!({"surface": "tab-spec1"})), spec),
        Err("view call tab.title takes only surface and title".to_string())
    );
    assert_eq!(
        spec_tab_call(
            &service(
                "runtime.data.set",
                json!({"surface": "tab-view1", "key": "rooms", "value": 1})
            ),
            spec
        ),
        Err("ui tab-view1: not a mounted spec surface of notes".to_string())
    );
    for (command, params, error) in [
        (
            "tab.state.read",
            json!({"surface": "tab-view1"}),
            "ui tab-view1: not a mounted spec surface of notes",
        ),
        (
            "tab.params",
            json!({"surface": "tab-view1", "params": null}),
            "ui tab-view1: not a mounted spec surface of notes",
        ),
        (
            "tab.state.write",
            json!({"surface": "tab-spec1"}),
            "view call tab.state.write takes only surface and state",
        ),
    ] {
        assert_eq!(
            spec_tab_call(&service(command, params), spec),
            Err(error.to_string()),
            "{command}"
        );
    }
    let status = |surface: &str| {
        service(
            "runtime.native.call",
            json!({"name": "registered", "payload": {"kind": "status", "name": "notes.state", "surface": surface}}),
        )
    };
    assert_eq!(
        status_surface(&status("tab-spec1"), SurfaceKind::Service, spec),
        Ok(Some("tab-spec1".to_string()))
    );
    assert_eq!(
        status_surface(&status("tab-view1"), SurfaceKind::Service, spec),
        Err("view call registered status notes.state surface tab-view1 is not a spec surface of notes".to_string())
    );
}

/// A service sends a value of a status of a spec surface of its plugin with that surface, which names the watches of the spec
/// surface; another surface is refused, and a value without `surface` stays the value of the service. A request that names the spec
/// surface is forwarded to the service with `served`
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
// contract: service.records-spec-statuses-with-the-service
#[test]
fn a_service_answers_the_statuses_of_its_spec_surfaces() {
    let spec = |surface: &str| surface == "tab-spec1";
    let service = |payload: Value| {
        let mut call = call(
            "runtime.native.call",
            json!({"name": "changed", "payload": payload}),
        );
        call.surface = "service/main/notes".to_string();
        call
    };
    let value = json!({"name": "notes.rows", "value": [1], "version": 1});
    let mut named = value.clone();
    named["surface"] = json!("tab-spec1");
    assert_eq!(
        changed_surface(&service(named), SurfaceKind::Service, spec),
        Ok("tab-spec1".to_string())
    );
    assert_eq!(
        changed_surface(&service(value.clone()), SurfaceKind::Service, spec),
        Ok("service/main/notes".to_string())
    );
    let mut other = value;
    other["surface"] = json!("tab-view1");
    assert_eq!(
        changed_surface(&service(other), SurfaceKind::Service, spec),
        Err(
            "view call changed status notes.rows surface tab-view1 is not a spec surface of notes"
                .to_string()
        )
    );
    assert_eq!(
        forward_served(
            "service/main/notes",
            "tab-spec1",
            7,
            "status.watch",
            &json!({"name": "notes.rows"})
        ),
        json!({"surface": "service/main/notes", "served": "tab-spec1", "method": "status.watch",
            "params": {"name": "notes.rows"}, "origin": 7})
    );
}

/// A window snapshot asks the document of a surface only for the entries of its own view: a spec surface whose registrations are
/// the statuses of its service has no view to ask, and a view that registered an entry of its own is asked
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
// contract: service.records-spec-statuses-with-the-service
#[test]
fn a_snapshot_asks_no_document_of_a_spec_surface_with_only_served_statuses() {
    let entry = |surface: &str, kind: &str, name: &str| Registration {
        surface: surface.to_string(),
        generation: 1,
        kind: kind.to_string(),
        name: name.to_string(),
    };
    let served = vec![(
        "tab-spec1".to_string(),
        "service/main/notes".to_string(),
        "notes.rows".to_string(),
    )];
    let registrations = vec![
        entry("tab-spec1", "status", "notes.rows"),
        entry("tab-view1", "element", "notes.editor"),
    ];
    assert!(!holds_view_entries(&registrations, &served, "tab-spec1"));
    assert!(holds_view_entries(&registrations, &served, "tab-view1"));
    assert!(!holds_view_entries(&registrations, &served, "tab-other"));
}

/// A service names a tab file of a spec surface of its plugin with `tab: true` and `surface`: the call becomes the call of that surface
/// with the other members, and `surface` without `tab: true` or of no spec surface is refused
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
// contract: service.serves-its-spec-surfaces
#[test]
fn a_service_names_the_tab_files_of_its_spec_surfaces() {
    let spec = |surface: &str| surface == "tab-spec1";
    let service = |command: &str, params: Value| {
        let mut call = call(command, params);
        call.surface = "service/main/notes".to_string();
        call
    };
    for (command, params, own) in [
        (
            "runtime.dataFile.append",
            json!({"surface": "tab-spec1", "name": "room.jsonl", "text": "x\n", "tab": true}),
            json!({"name": "room.jsonl", "text": "x\n", "tab": true}),
        ),
        (
            "runtime.dataFile.read",
            json!({"surface": "tab-spec1", "name": "room.jsonl", "from": 0, "to": 2, "tab": true}),
            json!({"name": "room.jsonl", "from": 0, "to": 2, "tab": true}),
        ),
        (
            "runtime.dataFile.remove",
            json!({"surface": "tab-spec1", "name": "room.jsonl", "tab": true}),
            json!({"name": "room.jsonl", "tab": true}),
        ),
    ] {
        let target = spec_tab_call(&service(command, params), spec)
            .unwrap()
            .unwrap();
        assert_eq!(
            (target.surface.as_str(), &target.params),
            ("tab-spec1", &own),
            "{command}"
        );
        assert_eq!(
            target.caller.as_deref(),
            Some("service/main/notes"),
            "{command}"
        );
    }
    assert_eq!(
        spec_tab_call(
            &service(
                "runtime.dataFile.append",
                json!({"name": "log.jsonl", "text": "y\n"})
            ),
            spec
        ),
        Ok(None)
    );
    assert_eq!(
        spec_tab_call(
            &service(
                "runtime.dataFile.append",
                json!({"surface": "tab-spec1", "name": "room.jsonl", "text": "x\n"})
            ),
            spec
        ),
        Err("view call runtime.dataFile.append takes surface only with tab true".to_string())
    );
    assert_eq!(
        spec_tab_call(
            &service(
                "runtime.dataFile.read",
                json!({"surface": "tab-view1", "name": "room.jsonl", "from": 0, "to": 0, "tab": true})
            ),
            spec
        ),
        Err("ui tab-view1: not a mounted spec surface of notes".to_string())
    );
}
