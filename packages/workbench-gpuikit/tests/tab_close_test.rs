//! The close mark of a tab of a card head runs `core.tab.close {tab}` on the shown space of the window: the tab leaves its card, the
//! card shows the next tab, and a card that loses its last tab closes when the layout can close it
//! ([card tabs](../../../docs/spec/example-model.md#card-tabs)).

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// card returns the stored card node id with a tab of notes for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({
        "card": id,
        "data": {
            "activeId": tabs[0],
            "tabs": tabs
                .iter()
                .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}"), "origin": {"directory": null}}))
                .collect::<Vec<Value>>(),
        },
    })
}

/// model returns the model of a window that shows the project p, whose space s1 holds the card a, with the tabs a1 and a2, beside
/// the card b, with the tab b1.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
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
                "state": {"root": {"cut": "x", "kids": [
                    {"share": 0.5, "node": card("a", &["a1", "a2"])},
                    {"share": 0.5, "node": card("b", &["b1"])},
                ]}},
                "leader": "a", "lastCard": 1, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows the model and calls a host that answers the read of the appearance with dark
/// and every other call with null, and draws a frame.
fn open(app: &mut TestAppContext) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
    });
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model(), calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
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
    cx.run_until_parked();
}

/// layout returns the stored layout of the space s1.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
}

/// perform runs command with params on the shell, as a press of its element does, and draws the next frame.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform(command, &params, cx);
            cx.notify();
        })
    });
    redraw(cx);
}

/// failures returns the place and the text of each error that the window shows.
fn failures(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| (failure.place.clone(), failure.text.clone()))
            .collect()
    })
}

#[test]
fn the_close_mark_of_a_tab_closes_the_tab_and_the_last_tab_closes_its_card() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app);
    // The close marks stand in the order of the tabs of the cards: a1, a2, b1.
    let close = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.card.tab-close")
        .map(|element| element.press.expect("the close mark has no press"))
        .next()
        .expect("the head of a draws the close mark of a1");
    cx.update(|window, cx| close(window, cx));
    redraw(cx);
    assert_eq!(
        failures(&shell, cx),
        [],
        "the close mark runs core.tab.close with its declared parameter tab"
    );
    let a = layout(&shell, cx)["state"]["root"]["kids"][0]["node"]["data"].clone();
    assert_eq!(
        (a["tabs"].as_array().map(Vec::len), &a["activeId"]),
        (Some(1), &json!("a2")),
        "a1 leaves a, which shows a2: {a}"
    );
    perform(&shell, cx, "core.tab.close", json!({"tab": "b1"}));
    assert_eq!(failures(&shell, cx), []);
    assert_eq!(
        layout(&shell, cx)["state"]["root"]["card"],
        "a",
        "the card b closes with its last tab"
    );
    perform(&shell, cx, "core.tab.close", json!({"id": "a2"}));
    assert_eq!(
        failures(&shell, cx),
        [(
            "core.tab.close".to_string(),
            "command core.tab.close: unknown parameter id".to_string()
        )]
    );
}
