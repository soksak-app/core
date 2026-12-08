//! The protections of the memory saver of a window: the reasons of the one enumeration of tab memory that the state of the window
//! holds for each tab ([memory saver](../../../docs/spec/plugins.md#memory-saver),
//! [tab memory](../../../docs/spec/exposure.md#tab-memory)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::shell::{Model, Project};

/// model returns the model of a window that loaded keeper, whose surface declares `surface.unload`, plain, whose surface does not,
/// back, which declares `background`, and backkeeper, which declares `background` and `surface.unload`, and shows the project p: its
/// active space s1 holds the card a with the keeper tabs k1, shown, and k2, the card b with the plain tab p1 and the card c with the
/// back tab g1, shown, and the backkeeper tab g2, and its space s2 the card d with the keeper tab k3. The tab state store holds the mark kept of k3.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "keeper", "title": "Keeper"}]},
    }}});
    let surface = |unload: bool| {
        let mut surface = json!({"composition": {"kind": "view", "page": "index.html"}});
        if unload {
            surface["unload"] = json!({"format": 1, "maxBytes": 4096});
        }
        surface
    };
    let manifests = [
        json!({"id": "keeper", "name": "Keeper", "mark": "K", "icon": "<path d=\"M2 2h12\"/>", "surface": surface(true)}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": "<path d=\"M2 2h12\"/>", "surface": surface(false)}),
        json!({"id": "back", "name": "Back", "mark": "B", "icon": "<path d=\"M2 2h12\"/>", "surface": surface(false),
               "background": {"sidecar": "vt", "operation": "session.open"}}),
        json!({"id": "backkeeper", "name": "Backkeeper", "mark": "B", "icon": "<path d=\"M2 2h12\"/>", "surface": surface(true),
               "background": {"sidecar": "vt", "operation": "session.open"}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab = |id: &str, plugin: &str| json!({"id": id, "plugin": plugin, "title": id, "origin": {"directory": null}});
    let card = |card: &str, tabs: Value| json!({"card": card, "data": {"activeId": tabs[0]["id"], "tabs": tabs}});
    let s1 = json!({"root": {"cut": "x", "kids": [
        {"share": 0.4, "node": card("a", json!([tab("k1", "keeper"), tab("k2", "keeper")]))},
        {"share": 0.3, "node": card("b", json!([tab("p1", "plain")]))},
        {"share": 0.3, "node": card("c", json!([tab("g1", "back"), tab("g2", "backkeeper")]))},
    ]}});
    let s2 = json!({"root": card("d", json!([tab("k3", "keeper")]))});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "named": 2,
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": s1, "leader": "a", "lastCard": 3, "focusedId": "a"}},
                {"id": "s2", "title": "space 2", "layout": {"state": s2, "leader": "d", "lastCard": 1, "focusedId": "d"}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
        .tab_states
        .open(&json!({"format": 1, "tabs": {"k3": {"kept": true}}}))
        .expect("the tab state store opens");
    model
}

/// reasons returns the reasons that protect the tab tab.
fn reasons(model: &Model, tab: &str) -> Vec<&'static str> {
    model.memory_reasons(tab).expect("the reasons of the tab")
}

/// The shown tab of each card of the shown space is shown, a tab of a plugin without `surface.unload` is undeclared, also beside
/// `background`, which keeps the session of a hidden tab in its sidecar and protects no tab, and a tab marked kept is kept; a hidden
/// tab without a source of a reason has none.
#[test]
fn each_tab_has_the_reasons_of_its_place_its_plugin_and_its_mark() {
    let model = model();
    assert_eq!(reasons(&model, "k1"), ["shown"]);
    assert_eq!(reasons(&model, "k2"), Vec::<&str>::new());
    assert_eq!(reasons(&model, "p1"), ["shown", "undeclared"]);
    assert_eq!(reasons(&model, "g1"), ["shown", "undeclared"]);
    assert_eq!(reasons(&model, "g2"), Vec::<&str>::new());
    assert_eq!(reasons(&model, "k3"), ["kept"]);
}

/// A tab whose surface reports unsaved changes is keep:modified until it reports them clean, and a tab whose view reports work in
/// progress through `tab.keep` is keep:busy until it reports the end of that work or its surface is disposed.
#[test]
fn reports_of_the_surface_keep_the_tab_until_they_end() {
    let mut model = model();
    model.set_modified("k2", true);
    model
        .tab_keep("k2", &json!({"reason": "busy", "on": true}))
        .expect("the busy report");
    assert_eq!(reasons(&model, "k2"), ["keep:modified", "keep:busy"]);
    model.set_modified("k2", false);
    model
        .tab_keep("k2", &json!({"reason": "busy", "on": false}))
        .expect("the end of the busy report");
    assert_eq!(reasons(&model, "k2"), Vec::<&str>::new());
    assert_eq!(
        model.tab_keep("k2", &json!({"reason": "media", "on": true})),
        Err("unknown keep reason: media".to_string())
    );
    assert_eq!(
        model.tab_keep("k2", &json!({"reason": "busy", "on": 1})),
        Err(r#"view call tab.keep requires {reason, on} with a text and a boolean, not {"reason":"busy","on":1}"#.to_string())
    );
}

/// While the setting memorySaver is off every tab is off, and the project home in front shows no tab.
#[test]
fn the_setting_off_and_the_project_home_change_the_reasons_of_every_tab() {
    let mut model = model();
    model
        .common
        .insert("memorySaver".into(), Value::Bool(false));
    assert_eq!(reasons(&model, "k1"), ["shown", "off"]);
    assert_eq!(reasons(&model, "k2"), ["off"]);
    model.common.insert("memorySaver".into(), Value::Bool(true));
    model.browsing = true;
    assert_eq!(reasons(&model, "k1"), Vec::<&str>::new());
}

/// A tab that no space of the window holds is refused, and a read of the mark kept before the tab state store is open is refused.
#[test]
fn an_unknown_tab_and_a_closed_store_are_refused() {
    let model = model();
    assert_eq!(
        model.memory_reasons("x9"),
        Err("tab x9 is no tab of window main".to_string())
    );
    let mut closed = model.clone();
    closed.tab_states = Default::default();
    assert_eq!(
        closed.memory_reasons("k1"),
        Err("the tab state store is not open".to_string())
    );
}
