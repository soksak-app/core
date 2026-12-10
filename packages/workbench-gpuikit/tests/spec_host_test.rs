//! The host of the spec surfaces of a gpuikit window ([plugin UI](../../../docs/spec/plugin-ui.md#messages),
//! [spec renderer](../../../docs/spec/spec-renderer.md)): the window mounts a spec surface for each tab, layer tab, shown tab overlay
//! and section of a spec composition, hidden ones included, reads its spec and the maxBytes of its `ui.surfaces` entry, tells the
//! subscribed service with `ui.mounted` and `ui.unmounted`, serves `ui.state`, `ui.patch` and `ui.rows.reply` of the service to the
//! mounted surfaces of its plugin, reports a mounted spec surface ready, and refuses a modal of a spec plugin.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px, size,
};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::spec_host::SpecInput;
use soksak_workbench_gpuikit::{
    binder::Binder,
    layers::Frame,
    placement::Held,
    shell::{Model, Project},
    spec_host::{
        SPEC_CALLS, SpecHost, SpecLayer, SpecMount, spec_layer_part, spec_request, spec_ui_of,
    },
    spec_surface::{SpecCall, SpecReply},
    surfaces::SurfaceSlots,
    top_layer::Part,
    view_commands,
    view_exposure::surfaces_status,
    window_snapshot::spec_group,
};

/// SPEC is the surface spec main of boxprobe: a status text of the title of the state.
const SPEC: &str = r#"{"kind": "statusText", "expose": "boxprobe.title", "props": {"color": "fg", "text": "/title"}}"#;

/// manifest is boxprobe: a spec surface main with a state of at most max_bytes bytes, the presentations tab, layer and modal, a
/// section list and a tab overlay peek of spec compositions.
fn manifest(max_bytes: Option<u64>) -> Value {
    let state = max_bytes.map_or(json!({}), |bytes| json!({"maxBytes": bytes}));
    json!({"id": "boxprobe", "name": "Box probe", "mark": "B", "icon": r#"<path d="M0 0h16v16H0z"/>"#,
        "surface": {"composition": {"kind": "spec", "ui": "main"}, "presentations": ["tab", "layer", "modal"]},
        "ui": {"surfaces": {"main": {"spec": "ui/main.json", "state": state}}},
        "service": {"page": "service.html"}})
}

/// model returns the window main that shows the project p, whose card a holds the boxprobe tabs tab-one, active, and tab-two, and
/// whose space holds the layer tab tab-layer.
fn model(max_bytes: Option<u64>) -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model =
        Model::declared("main", &environment, &[manifest(max_bytes)]).expect("the declared model");
    let tab = |id: &str| json!({"id": id, "plugin": "boxprobe", "title": id, "origin": {"directory": null}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "s1", "layout": {
                "state": {"root": {"card": "a", "data": {"activeId": "tab-one", "tabs": [tab("tab-one"), tab("tab-two")]}}},
                "leader": "a", "lastCard": 1, "focusedId": "a",
                "layers": [tab("tab-layer")],
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// read reads the spec of each mount as SPEC with the maxBytes of the model.
fn read(model: &Model) -> impl Fn(&SpecMount) -> Result<(String, Option<usize>), String> + '_ {
    move |mount| {
        let declared = model.spec_ui(&mount.plugin, &mount.ui)?;
        Ok((SPEC.to_string(), declared.max_bytes))
    }
}

#[test]
fn a_composition_of_the_kind_spec_names_its_ui_surface() {
    assert_eq!(
        spec_ui_of(&json!({"kind": "spec", "ui": "main"})),
        Some("main")
    );
    assert_eq!(
        spec_ui_of(&json!({"kind": "view", "page": "index.html"})),
        None
    );
}

#[test]
fn every_tab_of_a_spec_plugin_mounts_hidden_and_layer_tabs_included() {
    let model = model(None);
    let mut mounted: Vec<String> = model
        .spec_mounts(&[])
        .into_iter()
        .map(|mount| mount.surface)
        .collect();
    mounted.sort();
    assert_eq!(mounted, ["tab-layer", "tab-one", "tab-two"]);
}

/// The start of a spec tab carries the project whose space holds the tab, so a tab of an open project that the window does not show
/// mounts with that project, not the shown one, as its service calls run in the project of the surface
/// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
#[test]
fn a_spec_tab_of_a_hidden_project_mounts_with_its_own_project() {
    let mut model = model(None);
    let mut hidden = model.projects[0].clone();
    hidden.id = "q".into();
    hidden.title = "q".into();
    hidden.root = "/projects/q".into();
    hidden.record = json!({
        "activeSpaceId": "s1",
        "spaces": [{"id": "s1", "title": "s1", "layout": {
            "state": {"root": {"card": "a", "data": {"activeId": "tab-q", "tabs": [
                {"id": "tab-q", "plugin": "boxprobe", "title": "tab-q", "origin": {"directory": null}},
            ]}}},
            "leader": "a", "lastCard": 1, "focusedId": "a",
        }}],
    });
    model.projects.push(hidden);
    model.open.push("q".into());
    let mounts = model.spec_mounts(&[]);
    let project = |surface: &str| {
        mounts
            .iter()
            .find(|mount| mount.surface == surface)
            .map(|mount| mount.start["project"].clone())
    };
    assert_eq!(
        project("tab-one"),
        Some(json!({"id": "p", "root": "/projects/p"})),
        "a tab of the shown project"
    );
    assert_eq!(
        project("tab-q"),
        Some(json!({"id": "q", "root": "/projects/q"})),
        "a tab of a project that the window does not show takes its own project"
    );
}

#[test]
fn a_spec_tab_is_ready_once_its_surface_mounts_and_the_service_is_told() {
    let model = model(None);
    let mut host = SpecHost::default();
    let pushes = host.sync(model.spec_mounts(&[]), read(&model));
    assert!(
        pushes.is_empty(),
        "a service that has not subscribed is told nothing: {pushes:?}"
    );
    let mut model = model;
    model.spec_surfaces = host.statuses();
    let rows = surfaces_status(&model, &Held::default());
    let row = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["surface"] == "tab-one")
        .expect("core.surfaces lists the spec tab");
    assert_eq!(row["status"], json!({"phase": "ready", "error": null}));
    assert_eq!(row["composition"], "spec");
    let mounted = host.on("boxprobe");
    assert_eq!(mounted.len(), 3);
    let (plugin, event, data) = &mounted[0];
    assert_eq!((plugin.as_str(), *event), ("boxprobe", "ui.mounted"));
    assert_eq!(data["ui"], "main");
    assert_eq!(data["revision"], 0);
    assert_eq!(data["start"]["section"], Value::Null);
    // A surface that leaves the window is unmounted, and the subscribed service is told.
    let left = host.sync(Vec::new(), read(&model));
    assert_eq!(left.len(), 3);
    assert!(left.iter().all(|(_, event, _)| *event == "ui.unmounted"));
}

#[test]
fn the_service_is_served_the_mounted_surfaces_of_its_plugin_only() {
    let model = model(None);
    let mut host = SpecHost::default();
    host.sync(model.spec_mounts(&[]), read(&model));
    let answers: Rc<RefCell<Vec<String>>> = Rc::default();
    let answer = |answers: &Rc<RefCell<Vec<String>>>| {
        let answers = answers.clone();
        Box::new(move |answer: Result<SpecReply, String>| {
            answers
                .borrow_mut()
                .push(answer.map_or_else(|text| text, |reply| reply.outcome));
        })
    };
    let state = json!({"surface": "tab-one", "revision": 1, "state": {"title": "hello"}});
    assert_eq!(
        host.offer("other", "ui.state", state.clone(), answer(&answers))
            .unwrap_err(),
        "ui tab-one: not a mounted spec surface of other"
    );
    host.offer("boxprobe", "ui.state", state, answer(&answers))
        .expect("the offer");
    host.frame();
    assert_eq!(*answers.borrow(), ["applied"]);
}

#[test]
fn a_spec_surface_reads_the_max_bytes_of_its_declaration() {
    let model = model(Some(10));
    let mut host = SpecHost::default();
    host.sync(model.spec_mounts(&[]), read(&model));
    let answers: Rc<RefCell<Vec<String>>> = Rc::default();
    let kept = answers.clone();
    let state =
        json!({"surface": "tab-one", "revision": 1, "state": {"title": "more than ten bytes"}});
    host.offer(
        "boxprobe",
        "ui.state",
        state,
        Box::new(move |answer: Result<SpecReply, String>| {
            kept.borrow_mut()
                .push(answer.map_or_else(|text| text, |reply| reply.outcome));
        }),
    )
    .expect("the offer");
    host.frame();
    assert!(
        answers.borrow()[0].starts_with("ui tab-one: state of ")
            && answers.borrow()[0].ends_with(" exceeds 10"),
        "the state over maxBytes is refused: {:?}",
        answers.borrow()
    );
}

#[test]
fn a_modal_of_a_spec_surface_is_refused() {
    let mut model = model(None);
    let refused = model.layout_command(
        "core.layout.open",
        &json!({"card": "a", "plugin": "boxprobe", "presentation": "modal"}),
        &json!({"kind": "outside"}),
        &Binder::default(),
        Some(size(px(1200.), px(800.))),
    );
    assert_eq!(
        refused.unwrap_err(),
        "plugin boxprobe draws its surface from a spec, and a modal is a view"
    );
}

/// layered is model whose space holds the layers without a home tab-layer, shown at a frame, and tab-closed, closed.
fn layered() -> Model {
    let mut model = model(None);
    let layer = |id: &str, shown: bool| {
        json!({"id": id, "plugin": "boxprobe", "title": id, "origin": {"directory": null},
        "layer": {"frame": {"x": 80, "y": 90, "width": 300, "height": 200}, "shown": shown}})
    };
    model.projects[0].record["spaces"][0]["layout"]["layers"] =
        json!([layer("tab-layer", true), layer("tab-closed", false)]);
    model
}

#[test]
fn the_window_draws_a_shown_layer_of_a_spec_tab_at_its_frame() {
    let model = layered();
    assert_eq!(
        model.spec_layers(),
        vec![SpecLayer {
            surface: "tab-layer".to_string(),
            frame: Frame {
                x: 80.,
                y: 90.,
                width: 300.,
                height: 200.
            },
            raise: model.layer_raise("tab-layer"),
        }],
        "the shown layer of the spec tab is drawn by the window, the closed one is not"
    );
}

#[test]
fn a_press_of_a_spec_element_runs_on_the_service_with_the_drawn_revision() {
    let call = SpecCall {
        command: "boxprobe.open".to_string(),
        params: json!({"title": "hello"}).as_object().cloned().unwrap(),
        revision: 3,
    };
    let request = spec_request("tab-one", call, Some("b".to_string()));
    assert_eq!(
        view_commands::argument("boxprobe:service", 1, 7, request),
        json!({"surface": "boxprobe:service", "generation": 1, "id": 7, "command": "boxprobe.open",
            "params": {"title": "hello", "value": "b"}, "caller": {"kind": "surface", "surface": "tab-one"},
            "ui": {"surface": "tab-one", "revision": 3}})
    );
}

#[test]
fn an_element_of_an_inert_spec_surface_refuses_an_act_and_snapshots_inert() {
    let model = model(None);
    let mut host = SpecHost::default();
    host.sync(model.spec_mounts(&[]), read(&model));
    assert_eq!(host.inert_refusal("boxprobe.title"), None);
    assert_eq!(host.inert_refusal("core.none"), None);
    host.service_ended("boxprobe");
    assert_eq!(
        host.inert_refusal("boxprobe.title").as_deref(),
        Some(
            "element boxprobe.title of tab-layer is inert: the service of boxprobe is not running"
        )
    );
    let head = json!({"owner": "surface", "surface": "tab-one", "plugin": "boxprobe", "kind": "tab", "state": "loaded",
        "visible": true, "status": [], "commands": [], "element": []});
    let item = json!({"index": 0, "role": "text", "inert": false});
    let group = spec_group(head, vec![("boxprobe.title".to_string(), vec![item])], true);
    assert_eq!(
        group["element"],
        json!([{"name": "boxprobe.title", "items": [{"index": 0, "role": "text", "inert": true}]}])
    );
}

/// TopSpec draws the spec layer layer with a tree of its own size as a part of the top layer of slots.
struct TopSpec {
    layer: SpecLayer,
    slots: Rc<SurfaceSlots>,
}

impl Render for TopSpec {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(spec_layer_part(
            &self.layer,
            div().size_full().into_any_element(),
            Some(&self.slots),
        ))
    }
}

// A shown layer of a spec tab belongs to its card: it lies in the top layer of the window, above the native views of the cards, and
// stays in the base layer under the cover of a dialog surface, as the selection layer does; in the top layer it records its frame as
// an item, so the input shape of the layer takes its presses
// ([seats without a view](../../../docs/spec/spec-renderer.md#seats-without-a-view)).
#[test]
fn a_spec_layer_is_a_part_of_the_top_layer_at_its_frame() {
    assert!(Part::SpecLayers.lies_in_the_layer(false));
    assert!(!Part::SpecLayers.lies_in_the_layer(true));
    let layer = layered().spec_layers().remove(0);
    let slots = Rc::new(SurfaceSlots::default());
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| TopSpec {
        layer: layer.clone(),
        slots: slots.clone(),
    });
    // The window drew once as it opened; each frame of the shell begins its top items, so this frame does too.
    slots.begin_top();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let items = slots.top_items();
    assert_eq!(items.len(), 1, "one item for the spec layer");
    assert_eq!(items[0].id.as_ref(), "spec tab-layer");
    assert_eq!(items[0].radius, px(0.));
    assert_eq!(
        (items[0].bounds.origin.x, items[0].bounds.origin.y),
        (px(80.), px(90.))
    );
    assert_eq!(items[0].bounds.size, size(px(300.), px(200.)));
}

// A service asks for the start or the end of a drawn list with ui.scroll; a list that the surface does not draw, params of another
// form and a surface of another plugin are refused ([messages](../../../docs/spec/plugin-ui.md#messages)).
#[test]
fn a_service_scrolls_only_a_drawn_list_of_its_spec_surface() {
    assert!(SPEC_CALLS.contains(&"ui.scroll"));
    let model = model(None);
    let mut host = SpecHost::default();
    host.sync(model.spec_mounts(&[]), read(&model));
    for (plugin, params, want) in [
        (
            "boxprobe",
            json!({"surface": "tab-one", "list": "lines", "to": "end"}),
            "ui tab-one: list lines is not drawn",
        ),
        (
            "boxprobe",
            json!({"surface": "tab-one", "list": "lines", "to": "middle"}),
            "view call ui.scroll params must be {surface, list, to} with to start or end",
        ),
        (
            "boxprobe",
            json!({"surface": "tab-one", "list": "lines", "to": "end", "more": 1}),
            "view call ui.scroll params must be {surface, list, to} with to start or end",
        ),
        (
            "other",
            json!({"surface": "tab-one", "list": "lines", "to": "end"}),
            "ui tab-one: not a mounted spec surface of other",
        ),
    ] {
        assert_eq!(
            host.scroll(plugin, &params).unwrap_err(),
            want,
            "ui.scroll {params}"
        );
    }
}

// The text widget of a spec surface reports its text and keys through the press of the surface: "draft" sets the draft, an Enter of
// no modifier commits it, "Shift+Enter" and "Mod+Enter" commit nothing, and "blur" commits on blur
// ([local input](../../../docs/spec/spec-renderer.md#local-input)).
#[test]
fn the_text_widget_reports_set_the_draft_and_commit_it() {
    let model = model(None);
    let mut host = SpecHost::default();
    let spec = r#"{"kind": "TextArea", "expose": "boxprobe.note", "commit": {"command": "boxprobe.save", "on": ["enter", "blur"]}}"#;
    host.sync(model.spec_mounts(&[]), |mount| {
        let declared = model.spec_ui(&mount.plugin, &mount.ui)?;
        Ok((spec.to_string(), declared.max_bytes))
    });
    host.offer(
        "boxprobe",
        "ui.state",
        json!({"surface": "tab-one", "revision": 1, "state": {}}),
        Box::new(|_| {}),
    )
    .expect("the offer");
    host.frame();
    assert_eq!(
        host.input("tab-one", "boxprobe.note", "", "draft", Some("메모")),
        Some(SpecInput::Drafted)
    );
    for key in ["Shift+Enter", "Mod+Enter"] {
        assert_eq!(
            host.input("tab-one", "boxprobe.note", "", key, None),
            Some(SpecInput::Kept),
            "{key} commits nothing"
        );
    }
    let commit = |host: &mut SpecHost, event: &str| match host.input(
        "tab-one",
        "boxprobe.note",
        "",
        event,
        None,
    ) {
        Some(SpecInput::Commit(call, clear)) => (call.command, call.params["value"].clone(), clear),
        other => panic!("{event} gave {other:?}"),
    };
    assert_eq!(
        commit(&mut host, "blur"),
        ("boxprobe.save".to_string(), json!("메모"), false)
    );
    assert_eq!(
        commit(&mut host, "Enter"),
        ("boxprobe.save".to_string(), json!("메모"), true),
        "an Enter clears the draft once its commit ran"
    );
    host.committed("tab-one", "boxprobe.note", "");
    assert_eq!(
        host.input("tab-one", "boxprobe.title", "", "press", None),
        None,
        "another event is no report of a text widget"
    );
    assert_eq!(
        host.surface_of_id("tab-one")
            .unwrap()
            .draft("boxprobe.note", ""),
        ""
    );
}

// A press of a spec element is a command request: its end records workbench.command with the name, the duration and the result, a
// failure at the level warn with its error ([entrances](../../../docs/spec/logging.md#entrances)).
#[test]
fn a_spec_press_records_workbench_command() {
    let ran = soksak_workbench_gpuikit::events::command_event("boxprobe.go", 12, None);
    assert_eq!((ran.level, ran.event), ("debug", "workbench.command"));
    assert_eq!(
        ran.fields,
        json!({"name": "boxprobe.go", "micros": 12, "ok": true})
    );
    let failed =
        soksak_workbench_gpuikit::events::command_event("boxprobe.go", 3, Some("-32000: broken"));
    assert_eq!(failed.level, "warn");
    assert_eq!(
        failed.fields,
        json!({"name": "boxprobe.go", "micros": 3, "ok": false, "error": "-32000: broken"})
    );
}

#[test]
fn a_field_set_refuses_with_the_code_of_its_cause() {
    let model = model(None);
    let mut host = SpecHost::default();
    host.sync(model.spec_mounts(&[]), read(&model));
    let unmounted = host
        .field_set(&json!({"surface": "tab-none", "name": "boxprobe.title", "value": "a"}))
        .unwrap_err();
    assert_eq!(
        unmounted,
        soksak_workbench_gpuikit::registry::Refusal {
            code: soksak_workbench_gpuikit::registry::INVALID_PARAMS,
            message: "ui tab-none: not a mounted spec surface".to_string(),
        }
    );
    host.service_ended("boxprobe");
    let inert = host
        .field_set(&json!({"surface": "tab-layer", "name": "boxprobe.title", "value": "a"}))
        .unwrap_err();
    assert_eq!(
        inert,
        soksak_workbench_gpuikit::registry::Refusal {
            code: soksak_workbench_gpuikit::registry::INERT,
            message:
                "element boxprobe.title of tab-layer is inert: the service of boxprobe is not running"
                    .to_string(),
        },
        "an inert surface refuses with 1010 as on mygo and page"
    );
}

/// The text widget reports its caret, the keys of its open suggestion list, a pick and a mark of a row; the host opens the list at the
/// caret, runs the suggest command for Enter, Tab and a pick, and applies its answer {text, caret}; a blur closes the list.
#[test]
fn the_text_widget_reports_drive_its_suggestion_list() {
    let model = model(None);
    let mut host = SpecHost::default();
    let spec = r#"{"kind": "TextArea", "expose": "boxprobe.note",
        "commit": {"command": "boxprobe.say", "valueName": "text", "on": ["enter"]},
        "suggest": {"list": "members", "item": {"kind": "Text", "props": {"text": "item:/name"}}, "command": "boxprobe.mention"}}"#;
    host.sync(model.spec_mounts(&[]), |mount| {
        let declared = model.spec_ui(&mount.plugin, &mount.ui)?;
        Ok((spec.to_string(), declared.max_bytes))
    });
    let rows = json!([{"key": "a", "value": {"name": "Alice"}}, {"key": "b", "value": {"name": "albert"}},
        {"key": "c", "value": {"name": "Bob"}}]);
    host.offer(
        "boxprobe",
        "ui.state",
        json!({"surface": "tab-one", "revision": 1, "state": {},
            "lists": {"members": {"length": 3, "from": 0, "rows": rows}}}),
        Box::new(|_| {}),
    )
    .expect("the offer");
    host.frame();
    let input = |host: &mut SpecHost, event: &str, text: Option<&str>| {
        host.input("tab-one", "boxprobe.note", "", event, text)
    };
    let mention = |name: &str, text: &str, caret: usize| {
        let mut call = SpecCall {
            command: "boxprobe.mention".to_string(),
            params: Map::new(),
            revision: 1,
        };
        call.params.insert("name".into(), json!(name));
        call.params.insert("text".into(), json!(text));
        call.params.insert("caret".into(), json!(caret));
        SpecInput::Suggest(call)
    };
    assert_eq!(
        input(&mut host, "draft", Some("hi @al")),
        Some(SpecInput::Drafted)
    );
    assert_eq!(input(&mut host, "caret", Some("6")), Some(SpecInput::Kept));
    let shown = |host: &mut SpecHost| {
        host.surface_mut("tab-one")
            .unwrap()
            .suggestions("boxprobe.note", "", 6)
    };
    assert_eq!(shown(&mut host).mark.as_deref(), Some("a"));
    assert_eq!(input(&mut host, "ArrowDown", None), Some(SpecInput::Kept));
    assert_eq!(shown(&mut host).mark.as_deref(), Some("b"));
    assert_eq!(input(&mut host, "mark", Some("a")), Some(SpecInput::Kept));
    assert_eq!(shown(&mut host).mark.as_deref(), Some("a"));
    assert_eq!(
        input(&mut host, "Enter", None),
        Some(mention("Alice", "hi @al", 6)),
        "Enter of an open list runs the suggest command, not the commit"
    );
    assert_eq!(
        host.suggested(
            "tab-one",
            "boxprobe.note",
            "",
            &json!({"text": "hi @Alice ", "caret": 10})
        ),
        Some(10)
    );
    assert_eq!(
        host.surface_of_id("tab-one")
            .unwrap()
            .draft("boxprobe.note", ""),
        "hi @Alice "
    );
    assert_eq!(
        input(&mut host, "draft", Some("hi @b")),
        Some(SpecInput::Drafted)
    );
    assert_eq!(input(&mut host, "caret", Some("5")), Some(SpecInput::Kept));
    assert_eq!(
        input(&mut host, "pick", Some("c")),
        Some(mention("Bob", "hi @b", 5))
    );
    assert_eq!(
        input(&mut host, "draft", Some("x @a")),
        Some(SpecInput::Drafted)
    );
    assert_eq!(input(&mut host, "caret", Some("4")), Some(SpecInput::Kept));
    assert_eq!(
        input(&mut host, "Tab", None),
        Some(mention("Alice", "x @a", 4))
    );
    assert_eq!(input(&mut host, "caret", Some("4")), Some(SpecInput::Kept));
    assert_eq!(input(&mut host, "blur", None), Some(SpecInput::Kept));
    assert!(
        host.surface_mut("tab-one")
            .unwrap()
            .caret("boxprobe.note", "")
            .is_none(),
        "a blur hides the list"
    );
    match input(&mut host, "Enter", None) {
        Some(SpecInput::Commit(call, true)) => assert_eq!(call.command, "boxprobe.say"),
        other => panic!("Enter of a closed list commits: {other:?}"),
    }
}
