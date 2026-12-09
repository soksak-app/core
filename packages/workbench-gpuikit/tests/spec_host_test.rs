//! The host of the spec surfaces of a gpuikit window ([plugin UI](../../../docs/spec/plugin-ui.md#messages),
//! [spec renderer](../../../docs/spec/spec-renderer.md)): the window mounts a spec surface for each tab, layer tab, shown tab overlay
//! and section of a spec composition, hidden ones included, reads its spec and the maxBytes of its `ui.surfaces` entry, tells the
//! subscribed service with `ui.mounted` and `ui.unmounted`, serves `ui.state`, `ui.patch` and `ui.rows.reply` of the service to the
//! mounted surfaces of its plugin, reports a mounted spec surface ready, and refuses a modal of a spec plugin.

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    placement::Held,
    shell::{Model, Project},
    spec_host::{SpecHost, SpecMount, spec_ui_of},
    spec_surface::SpecReply,
    view_exposure::surfaces_status,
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
        &Binder::default(),
        Some(size(px(1200.), px(800.))),
    );
    assert_eq!(
        refused.unwrap_err(),
        "plugin boxprobe draws its surface from a spec, and a modal is a view"
    );
}
