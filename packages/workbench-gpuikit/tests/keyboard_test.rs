//! The keyboard of a window of the gpuikit workbench
//! ([the keyboard follows the focus ring](../../../docs/spec/exposure.md#the-keyboard-follows-the-focus-ring)): the window gives
//! the keyboard to the active surface of the focused card with `surfaceFocus {surface}`, before the placement that shows a surface
//! that the host holds and after the placement that shows a surface that it does not hold, the shown overlay of the active tab
//! takes it in place of the tab, and each release of a left press on the workbench sends the decided call
//! `surfaceFocus {surface, decided: true}` ([keyboard of a surface](../../../docs/spec/native-surfaces.md#keyboard-of-a-surface)).

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{
    Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size,
};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// model returns the model of the window main that shows the project p, whose space s1 holds the card main with the view tabs
/// tab-aaaaaa and tab-bbbbbb of notes, tab-aaaaaa active and the card focused; overlay is the member `overlay` of tab-aaaaaa, which
/// names the overlay gui of the plugin lens.
fn model(overlay: Option<&str>) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}, "categories": ["edit"]}),
        json!({"id": "lens", "name": "Lens", "tabOverlays": [
            {"id": "gui", "label": "GUI", "on": {"category": "edit"}, "composition": {"kind": "view", "page": "gui.html"}},
        ]}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab = |id: &str| json!({"id": id, "plugin": "notes", "title": format!("tab {id}"), "origin": {"directory": null}});
    let mut first = tab("tab-aaaaaa");
    if let Some(overlay) = overlay {
        first["overlays"] = json!([overlay]);
        first["overlay"] = json!(overlay);
    }
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "main", "data": {
                    "activeId": "tab-aaaaaa",
                    "tabs": [first, tab("tab-bbbbbb")],
                }}},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window whose shell shows model, records each host call into the returned record, draws frames at the default size
/// of the test platform and returns the keyboard calls and the placements of those frames, then resizes the window to 1200 by 800,
/// which only places the shown surfaces again, and draws frames.
fn open(
    app: &mut TestAppContext,
    model: Model,
) -> (Entity<Shell>, &mut VisualTestContext, Record, Vec<Step>) {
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
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    settle(cx);
    let opened = steps(&record);
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    let resized = steps(&record);
    assert!(
        resized.iter().all(|step| matches!(step, Step::Place(_))),
        "the resize moves no keyboard: {resized:?}"
    );
    (shell, cx, record, opened)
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

/// Step is a keyboard call or a placement of the record: the argument of `surfaceFocus`, or the ids of the visible surfaces of
/// `syncSurfaces`.
#[derive(Debug, PartialEq)]
enum Step {
    Focus(Value),
    Place(Vec<String>),
}

/// steps takes the keyboard calls and the placements from the record, in their order.
fn steps(record: &Record) -> Vec<Step> {
    std::mem::take(&mut *record.lock().expect("the record of the calls"))
        .into_iter()
        .filter_map(|(name, argument)| match name.as_str() {
            "surfaceFocus" => Some(Step::Focus(argument)),
            "syncSurfaces" => Some(Step::Place(
                argument["surfaces"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|surface| surface["visible"] == true)
                    .filter_map(|surface| surface["id"].as_str().map(str::to_string))
                    .collect(),
            )),
            _ => None,
        })
        .collect()
}

/// run runs command with params and draws the frames that follow it.
fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    let ran = cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    assert!(ran.is_ok(), "{command}: {ran:?}");
    settle(cx);
}

#[test]
fn the_keyboard_follows_the_active_surface_of_the_focused_card() {
    let mut app = TestAppContext::single();
    let (shell, cx, record, opened) = open(&mut app, model(None));
    // The host holds no surface of the first placement, so the call follows the placement.
    assert_eq!(
        opened,
        [
            Step::Place(vec!["tab-aaaaaa".into()]),
            Step::Focus(json!({"surface": "tab-aaaaaa"})),
        ]
    );
    run(&shell, cx, "core.tab.select", json!({"tab": "tab-bbbbbb"}));
    assert_eq!(
        steps(&record),
        [
            Step::Place(vec!["tab-bbbbbb".into()]),
            Step::Focus(json!({"surface": "tab-bbbbbb"})),
        ]
    );
    // The host holds tab-aaaaaa hidden, so the call goes before the placement that shows it.
    run(&shell, cx, "core.tab.select", json!({"tab": "tab-aaaaaa"}));
    assert_eq!(
        steps(&record),
        [
            Step::Focus(json!({"surface": "tab-aaaaaa"})),
            Step::Place(vec!["tab-aaaaaa".into()]),
        ]
    );
    // A card without the focus ring leaves the keyboard to the workbench.
    run(&shell, cx, "core.card.focus", json!({"card": null}));
    assert_eq!(steps(&record), [Step::Focus(json!({"surface": null}))]);
    run(&shell, cx, "core.card.focus", json!({"card": "main"}));
    assert_eq!(
        steps(&record),
        [Step::Focus(json!({"surface": "tab-aaaaaa"}))]
    );
}

#[test]
fn the_shown_overlay_of_the_active_tab_takes_the_keyboard() {
    let mut app = TestAppContext::single();
    let (shell, cx, record, opened) = open(&mut app, model(Some("lens.gui")));
    let overlay = "overlay/tab-aaaaaa/lens.gui";
    assert_eq!(
        opened,
        [
            Step::Place(vec![overlay.into()]),
            Step::Focus(json!({"surface": overlay})),
        ]
    );
    // The hide of the overlay gives the keyboard to its tab, which the host does not hold yet.
    let shown = json!({"tab": "tab-aaaaaa", "overlay": "lens.gui", "shown": false});
    run(&shell, cx, "core.tab.overlay", shown);
    assert_eq!(
        steps(&record),
        [
            Step::Place(vec!["tab-aaaaaa".into()]),
            Step::Focus(json!({"surface": "tab-aaaaaa"})),
        ]
    );
    // The host keeps the hidden overlay, so its show moves the keyboard before the placement.
    let shown = json!({"tab": "tab-aaaaaa", "overlay": "lens.gui", "shown": true});
    run(&shell, cx, "core.tab.overlay", shown);
    assert_eq!(
        steps(&record),
        [
            Step::Focus(json!({"surface": overlay})),
            Step::Place(vec![overlay.into()]),
        ]
    );
}

#[test]
fn each_left_release_on_the_workbench_sends_the_decided_call() {
    let mut app = TestAppContext::single();
    let (_shell, cx, record, _) = open(&mut app, model(None));
    // A press on the status bar changes no ring, and its release still asks for the decision.
    let at = point(px(600.), px(795.));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    settle(cx);
    assert_eq!(
        steps(&record),
        [Step::Focus(
            json!({"surface": "tab-aaaaaa", "decided": true})
        )]
    );
    // A release of another button asks for none.
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    settle(cx);
    assert_eq!(steps(&record), []);
}
