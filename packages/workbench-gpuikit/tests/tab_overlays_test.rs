//! `core.tab.overlay` shows a tab overlay over its tab or hides it: the tab stores the shown overlay as its member `overlay`, the
//! command answers `{tab, overlay, shown, surface}` the same when it changes nothing, and an overlay that is not an overlay of the
//! tab is refused and changes nothing ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).

use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::shell::{Model, Project};

/// The plugins of the window: termprobe serves the category terminal, otherprobe the category edit, and guiprobe declares the
/// overlay gui on every terminal tab, the overlay log on terminal tabs whose program is claude, and the overlay note on edit tabs.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "termprobe", "surface": {}, "categories": ["terminal"]}),
        json!({"id": "otherprobe", "surface": {}, "categories": ["edit"]}),
        json!({"id": "guiprobe", "tabOverlays": [
            {"id": "gui", "label": "GUI", "on": {"category": "terminal"}, "composition": {"kind": "view", "page": "gui.html"}},
            {"id": "log", "label": "Log", "on": {"category": "terminal", "apps": ["claude"]},
             "composition": {"kind": "view", "page": "log.html"}},
            {"id": "note", "label": "Note", "on": {"category": "edit"}, "composition": {"kind": "view", "page": "note.html"}},
        ]}),
    ]
}

/// model returns the model of a window that loaded the plugins of manifests and shows the project p: its active space s1 holds the
/// focused card a with the terminal tabs t1, active, and t2, which stores the overlay log in its member overlays, and the card b
/// with the edit tab e1; its space s2 holds the card c with the terminal tab t3.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "termprobe", "title": "Terminal"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &manifests()).expect("the declared model");
    let card = |card: &str, tabs: Value| json!({"card": card, "data": {"activeId": tabs[0]["id"], "tabs": tabs}});
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", json!([
            {"id": "t1", "plugin": "termprobe", "title": "t1"},
            {"id": "t2", "plugin": "termprobe", "title": "t2", "overlays": ["guiprobe.log"]},
        ]))},
        {"share": 0.5, "node": card("b", json!([{"id": "e1", "plugin": "otherprobe", "title": "e1"}]))},
    ]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": state, "leader": "a", "lastCard": 2, "focusedId": "a"}},
                {"id": "s2", "title": "space 2", "layout": {
                    "state": {"root": card("c", json!([{"id": "t3", "plugin": "termprobe", "title": "t3"}]))},
                    "leader": "c", "lastCard": 1, "focusedId": "c",
                }},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// overlay runs core.tab.overlay with tab, overlay and shown on model.
fn overlay(model: &mut Model, tab: &str, name: &str, shown: bool) -> Result<Value, String> {
    model.run(
        "core.tab.overlay",
        &json!({"tab": tab, "overlay": name, "shown": shown}),
    )
}

/// answer is the answer of core.tab.overlay for tab, overlay and shown.
fn answer(tab: &str, name: &str, shown: bool) -> Value {
    json!({"tab": tab, "overlay": name, "shown": shown, "surface": format!("overlay/{tab}/{name}")})
}

/// tab returns the stored tab id of the active space of the shown project of model.
fn tab(model: &Model, id: &str) -> Value {
    let root =
        &model.opened().expect("the shown project").record["spaces"][0]["layout"]["state"]["root"];
    root["kids"]
        .as_array()
        .expect("the kids of the root")
        .iter()
        .flat_map(|kid| {
            kid["node"]["data"]["tabs"]
                .as_array()
                .expect("the tabs of a card")
                .clone()
        })
        .find(|tab| tab["id"] == id)
        .unwrap_or_else(|| panic!("no tab {id}"))
}

#[test]
fn a_show_stores_the_overlay_on_its_tab_and_answers_the_same_when_applied_again() {
    let mut model = model();
    let before = model.opened().expect("the shown project").record.clone();
    assert_eq!(
        overlay(&mut model, "t1", "guiprobe.gui", true),
        Ok(answer("t1", "guiprobe.gui", true))
    );
    assert_eq!(
        tab(&model, "t1")["overlay"],
        "guiprobe.gui",
        "the stored member overlay"
    );
    let shown = model.opened().expect("the shown project").record.clone();
    assert_eq!(
        overlay(&mut model, "t1", "guiprobe.gui", true),
        Ok(answer("t1", "guiprobe.gui", true))
    );
    assert_eq!(
        model.opened().expect("the shown project").record,
        shown,
        "the second show changes nothing"
    );
    let mut expected = before;
    expected["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["tabs"][0]["overlay"] =
        json!("guiprobe.gui");
    assert_eq!(
        shown, expected,
        "the show changes only the member overlay of the tab, so the active tab and the focused card stay"
    );
}

#[test]
fn a_hide_removes_the_member_and_answers_the_same_when_applied_again() {
    let mut model = model();
    let before = model.opened().expect("the shown project").record.clone();
    overlay(&mut model, "t1", "guiprobe.gui", true).expect("the show");
    assert_eq!(
        overlay(&mut model, "t1", "guiprobe.gui", false),
        Ok(answer("t1", "guiprobe.gui", false))
    );
    assert_eq!(
        model.opened().expect("the shown project").record,
        before,
        "the hide removes the member overlay"
    );
    assert_eq!(
        overlay(&mut model, "t1", "guiprobe.gui", false),
        Ok(answer("t1", "guiprobe.gui", false))
    );
    assert_eq!(
        model.opened().expect("the shown project").record,
        before,
        "the second hide changes nothing"
    );
}

#[test]
fn showing_another_overlay_of_the_tab_hides_the_first_and_hiding_the_hidden_one_keeps_the_shown_one()
 {
    let mut model = model();
    overlay(&mut model, "t2", "guiprobe.gui", true).expect("the show of gui");
    assert_eq!(
        overlay(&mut model, "t2", "guiprobe.log", true),
        Ok(answer("t2", "guiprobe.log", true))
    );
    assert_eq!(
        tab(&model, "t2")["overlay"],
        "guiprobe.log",
        "one overlay of a tab is shown at a time"
    );
    assert_eq!(
        overlay(&mut model, "t2", "guiprobe.gui", false),
        Ok(answer("t2", "guiprobe.gui", false))
    );
    assert_eq!(
        tab(&model, "t2")["overlay"],
        "guiprobe.log",
        "the hide of a hidden overlay keeps the shown one"
    );
}

#[test]
fn current_names_the_active_tab_of_the_focused_card() {
    let mut model = model();
    assert_eq!(
        overlay(&mut model, "current", "guiprobe.gui", true),
        Ok(answer("t1", "guiprobe.gui", true))
    );
    assert_eq!(tab(&model, "t1")["overlay"], "guiprobe.gui");
}

#[test]
fn the_overlays_of_a_tab_are_the_matching_the_stored_and_the_opened_ones_in_plugin_order() {
    let mut model = model();
    assert_eq!(
        model.tab_overlays(&tab(&model, "t1")),
        ["guiprobe.gui"],
        "an overlay with apps matches no tab without a program state"
    );
    assert_eq!(
        model.tab_overlays(&tab(&model, "t2")),
        ["guiprobe.gui", "guiprobe.log"],
        "an overlay that matched before stays"
    );
    assert_eq!(model.tab_overlays(&tab(&model, "e1")), ["guiprobe.note"]);
    let stored = json!({"id": "t9", "plugin": "termprobe", "overlay": "guiprobe.log"});
    assert_eq!(
        model.tab_overlays(&stored),
        ["guiprobe.gui", "guiprobe.log"],
        "the stored shown overlay is an overlay of its tab"
    );
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["tabs"]
        [0]["overlay"] = json!("guiprobe.log");
    overlay(&mut model, "t1", "guiprobe.log", false).expect("the hide of the stored overlay");
    assert_eq!(
        model.tab_overlays(&tab(&model, "t1")),
        ["guiprobe.gui"],
        "a hide opens nothing, so an overlay that only the member named is no overlay of the tab after it"
    );
    overlay(&mut model, "t2", "guiprobe.log", true).expect("the show of log");
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["tabs"][1]
        .as_object_mut()
        .expect("the tab t2")
        .retain(|key, _| key != "overlays" && key != "overlay");
    assert_eq!(
        model.tab_overlays(&tab(&model, "t2")),
        ["guiprobe.gui", "guiprobe.log"],
        "an overlay that a show opened stays an overlay of its tab"
    );
}

// contract: tab-overlay.refusals
#[test]
fn an_overlay_that_is_not_an_overlay_of_the_tab_or_a_tab_outside_the_shown_space_is_refused_and_changes_nothing()
 {
    let mut model = model();
    let before = model.clone();
    let refusals = [
        (
            "e1",
            "guiprobe.gui",
            true,
            "tab overlay guiprobe.gui does not match tab e1",
        ),
        (
            "t1",
            "guiprobe.log",
            true,
            "tab overlay guiprobe.log does not match tab t1",
        ),
        (
            "t1",
            "guiprobe.none",
            true,
            "tab overlay guiprobe.none does not match tab t1",
        ),
        (
            "t1",
            "otherprobe.gui",
            false,
            "tab overlay otherprobe.gui does not match tab t1",
        ),
        (
            "current",
            "guiprobe.note",
            true,
            "tab overlay guiprobe.note does not match tab t1",
        ),
        (
            "t3",
            "guiprobe.gui",
            true,
            "tab t3 is in space s2, which is not active",
        ),
        (
            "t9",
            "guiprobe.gui",
            true,
            "tab t9 is not in the layout of window main",
        ),
    ];
    for (tab, name, shown, error) in refusals {
        assert_eq!(
            overlay(&mut model, tab, name, shown),
            Err(error.to_string()),
            "{tab} {name}"
        );
    }
    assert_eq!(
        model.run(
            "core.tab.overlay",
            &json!({"tab": "t1", "overlay": "guiprobe.gui"})
        ),
        Err("shown must be a boolean".to_string())
    );
    assert_eq!(model, before, "a refusal changes nothing");
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["activeId"] =
        Value::Null;
    let no_active = model.clone();
    assert_eq!(
        overlay(&mut model, "current", "guiprobe.gui", true),
        Err("tab current names no tab: card a of window main has no active tab".to_string()),
        "current in a focused card without an active tab"
    );
    assert_eq!(model, no_active, "a refusal changes nothing");
    model.projects[0].record["spaces"][0]["layout"]["focusedId"] = Value::Null;
    let no_focus = model.clone();
    assert_eq!(
        overlay(&mut model, "current", "guiprobe.gui", true),
        Err("card current names no card: window main has no focused card".to_string()),
        "current without a focused card"
    );
    assert_eq!(model, no_focus, "a refusal changes nothing");
}
