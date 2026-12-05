//! `core.tab.overlay` shows a tab overlay over its tab or hides it: the tab stores the shown overlay as its member `overlay`, the
//! command answers `{tab, overlay, shown, surface}` the same when it changes nothing, and an overlay that is not an overlay of the
//! tab is refused and changes nothing ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, Role, TestAppContext, VisualTestContext, base::test_support, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    program_state::{ProgramState, State},
    registry::{self, Changed},
    shell::{Model, Project, Shell},
};

/// The plugins of the window: termprobe serves the category terminal, otherprobe the category edit, and guiprobe declares the
/// overlay gui on every terminal tab, the overlay log on terminal tabs whose program is claude, and the overlay note on edit tabs.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "termprobe", "name": "Termprobe", "mark": "T", "surface": {}, "categories": ["terminal"]}),
        json!({"id": "otherprobe", "name": "Otherprobe", "mark": "O", "surface": {}, "categories": ["edit"]}),
        json!({"id": "guiprobe", "name": "Guiprobe", "tabOverlays": [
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

/// program returns the program state working of pid 7 whose program is app, or that names no program for None.
fn program(app: Option<&str>) -> ProgramState {
    ProgramState {
        state: State::Working,
        pid: Some(7),
        app: app.map(str::to_string),
    }
}

/// stored_overlays returns the member `overlays` of the stored tab id of the active space of the shown project of model.
fn stored_overlays(model: &Model, id: &str) -> Value {
    tab(model, id)
        .get("overlays")
        .cloned()
        .unwrap_or(Value::Null)
}

/// An overlay that lists `apps` matches a tab of its category whose program state names one of them, and after each change of a
/// program state each tab of the shown space stores in its member `overlays` the overlays that it is offered, so an overlay that
/// matched stays an overlay of its tab after the program state ends, and a tab that no overlay matched stores none
/// ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[test]
fn a_program_state_with_a_listed_app_offers_the_overlay_and_the_tab_keeps_it_after_the_program_ends()
 {
    let mut model = model();
    model.take_program("t1", Some(program(Some("vim"))));
    model.take_program("e1", Some(program(Some("claude"))));
    assert_eq!(
        model.tab_overlays(&tab(&model, "t1")),
        ["guiprobe.gui"],
        "another program matches no overlay that lists apps"
    );
    assert_eq!(
        model.tab_overlays(&tab(&model, "e1")),
        ["guiprobe.note"],
        "a listed app of a tab of another category matches no overlay of the category terminal"
    );
    model.take_program("t1", Some(program(None)));
    assert_eq!(
        model.tab_overlays(&tab(&model, "t1")),
        ["guiprobe.gui"],
        "a program state without an app matches no overlay that lists apps"
    );
    assert_eq!(
        model.program("t1"),
        Some(&program(None)),
        "the model holds the program state of the tab"
    );
    model.take_program("t1", Some(program(Some("claude"))));
    assert_eq!(
        model.tab_overlays(&tab(&model, "t1")),
        ["guiprobe.gui", "guiprobe.log"]
    );
    model.take_program("t1", None);
    assert_eq!(model.program("t1"), None, "the program state ended");
    assert_eq!(
        model.tab_overlays(&tab(&model, "t1")),
        ["guiprobe.gui", "guiprobe.log"],
        "the overlay that matched stays an overlay of the tab"
    );
    assert_eq!(
        stored_overlays(&model, "t1"),
        json!(["guiprobe.gui", "guiprobe.log"]),
        "the tab stores the overlays that it was offered in their order"
    );
    assert_eq!(
        stored_overlays(&model, "t2"),
        json!(["guiprobe.log", "guiprobe.gui"]),
        "a tab keeps its stored overlays first and adds the ones that it is offered after them"
    );
    assert_eq!(stored_overlays(&model, "e1"), json!(["guiprobe.note"]));
    let other = &model.opened().expect("the shown project").record["spaces"][1]["layout"]["state"]
        ["root"]["data"]["tabs"][0];
    assert_eq!(
        other.get("overlays"),
        None,
        "a tab of a space that the window does not show stores nothing"
    );
}

/// A program state in a window whose loaded plugins declare no overlay leaves the stored layout as it was.
#[test]
fn a_tab_that_no_overlay_matches_stores_no_overlays() {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "termprobe", "title": "Terminal"}]},
    }}});
    let mut model = Model::declared(
        "main",
        &environment,
        &[json!({"id": "termprobe", "name": "Termprobe", "mark": "T", "surface": {}, "categories": ["terminal"]})],
    )
    .expect("the declared model");
    let mut shown = self::model();
    shown.plugins = model.plugins.clone();
    model.projects = shown.projects;
    model.open = shown.open;
    model.shown = shown.shown;
    let before = model.opened().expect("the shown project").record.clone();
    model.take_program("t1", Some(program(Some("claude"))));
    assert_eq!(
        model.opened().expect("the shown project").record,
        before,
        "no loaded plugin declares an overlay, so no tab stores overlays"
    );
}

/// open opens a window of 1200 by 800 whose shell shows model and whose host answers the appearance dark and every other call with
/// null, draws a frame and returns the binder, the shell and the window.
fn open(
    app: &mut TestAppContext,
    model: Model,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| {
            let calls = Arc::new(|name: &str, _| match name {
                "appearance" => Ok(json!({"mode": "dark"})),
                _ => Ok(Value::Null),
            });
            Shell::new(binder, model, calls, window, cx)
        }
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    (binder, shell, cx)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}

/// grid reads the status `core.grid` of the window.
fn grid(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.grid"}), &changed)
        })
    })
    .expect("the status core.grid")
}

/// grid_tab returns the entry of `core.grid` of the tab id.
fn grid_tab(grid: &Value, id: &str) -> Value {
    grid["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .flat_map(|card| card["tabs"].as_array().expect("the tabs of a card").clone())
        .find(|tab| tab["tab"] == id)
        .unwrap_or_else(|| panic!("core.grid reports no tab {id}: {grid}"))
}

/// `core.grid` reports the program state of each tab as `program` and its overlays as `overlays`, `{overlay, label, shown}` in their
/// order, `[]` for a tab without one ([status](../../../docs/spec/program-state.md#status),
/// [tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
#[test]
fn core_grid_reports_the_program_state_and_the_overlays_of_each_tab() {
    let mut model = model();
    model.take_program("t1", Some(program(Some("claude"))));
    overlay(&mut model, "t1", "guiprobe.log", true).expect("the show of log");
    let mut app = TestAppContext::single();
    let (_, shell, cx) = open(&mut app, model);
    let value = grid(&shell, cx);
    let t1 = grid_tab(&value, "t1");
    assert_eq!(
        t1["program"],
        json!({"state": "working", "pid": 7, "app": "claude"})
    );
    assert_eq!(
        t1["overlays"],
        json!([
            {"overlay": "guiprobe.gui", "label": "GUI", "shown": false},
            {"overlay": "guiprobe.log", "label": "Log", "shown": true},
        ])
    );
    let e1 = grid_tab(&value, "e1");
    assert_eq!(e1["program"], Value::Null);
    assert_eq!(
        e1["overlays"],
        json!([{"overlay": "guiprobe.note", "label": "Note", "shown": false}])
    );
}

/// toggles returns the accessible name and the pressed state of each drawn toggle of a tab overlay of the last frame, in their order,
/// with the left and the right edge of each.
fn toggles(binder: &Binder, cx: &mut VisualTestContext) -> Vec<(String, bool, f32, f32)> {
    let snapshots = cx.update(|window, _| test_support::snapshots(window));
    binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.tab.overlay")
        .filter_map(|element| {
            let bounds = element.bounds?;
            let snapshot = snapshots
                .iter()
                .find(|snapshot| {
                    snapshot.role() == Some(Role::Button) && snapshot.bounds() == bounds
                })
                .unwrap_or_else(|| panic!("no button at the toggle {bounds:?}"));
            Some((
                snapshot.label().unwrap_or_default().to_string(),
                snapshot.checked() == Some(true),
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.x + bounds.size.width),
            ))
        })
        .collect()
}

/// The head of each card draws a toggle for each overlay of its shown tab in their order, after its tabs and before its tools, also
/// for an overlay that matched before the program state ended; a press of a toggle runs `core.tab.overlay` with `{tab, overlay,
/// shown}`, which shows the overlay, and the toggle is pressed then ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
// contract: tab-overlay.matches-category-and-app, tab-overlay.stays-after-the-program-ends
#[test]
fn the_head_of_a_card_draws_a_toggle_for_each_overlay_of_its_shown_tab() {
    let mut model = model();
    model.take_program("t1", Some(program(Some("claude"))));
    model.take_program("t1", None);
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app, model);
    let drawn = toggles(&binder, cx);
    let names: Vec<(&str, bool)> = drawn
        .iter()
        .map(|(label, shown, ..)| (label.as_str(), *shown))
        .collect();
    assert_eq!(
        names,
        [("GUI", false), ("Log", false), ("Note", false)],
        "the toggles of t1, the shown tab of a, and of e1, the shown tab of b"
    );
    let edge = |name: &str, index: usize| {
        let bounds = binder
            .tree()
            .into_iter()
            .filter(|element| element.name == name)
            .nth(index)
            .and_then(|element| element.bounds)
            .unwrap_or_else(|| panic!("the drawn element {name} {index}"));
        (
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.x + bounds.size.width),
        )
    };
    let tab = edge("core.card.tab", 0);
    let add = edge("core.card.add", 0);
    assert!(
        drawn[0].2 >= tab.1 && drawn[1].3 <= add.0,
        "the toggles {drawn:?} stand after the active tab {tab:?} and before the tools {add:?} of a"
    );
    let acted = cx.update(|window, cx| {
        registry::answer(
            &binder,
            "element.act",
            &json!({"name": "core.tab.overlay", "index": 0, "action": "click"}),
            window,
            cx,
        )
    });
    assert!(acted.is_ok(), "{acted:?}");
    redraw(cx);
    let stored = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .opened()
            .map(|project| project.record.clone())
    });
    let stored = stored.expect("the shown project");
    assert_eq!(
        stored["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["tabs"][0]["overlay"],
        "guiprobe.gui",
        "the press showed the overlay gui over t1"
    );
    assert!(
        toggles(&binder, cx)[0].1,
        "the toggle of a shown overlay is pressed"
    );
    assert_eq!(
        grid_tab(&grid(&shell, cx), "t1")["overlays"][0]["shown"],
        true
    );
}
