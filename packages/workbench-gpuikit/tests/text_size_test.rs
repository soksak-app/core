//! The text size of the window follows [text size](../../../docs/spec/text-size.md): the scope is the place that the pointer pressed
//! last, the focused card until then, `core.text.larger`, `core.text.smaller` and `core.text.reset` move the factor of the scope
//! along the text size steps, the frame factor is the common setting `textSize`, a card factor is `textSize` in the layout data of
//! the card, and the status `core.text` reports the scope with the factors.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, point, px,
    size,
};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// card returns the stored card node id with one tab of plain.
fn card(id: &str) -> Value {
    json!({"card": id, "data": {"activeId": format!("t-{id}"), "tabs": [{"id": format!("t-{id}"), "plugin": "plain", "title": id, "origin": {"directory": null}}]}})
}

/// model returns the model of the window main that shows the project p: its active space s1 holds the cards a and b side by side
/// and focuses a, and its space s2 holds the card far.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let pair = json!({"cut": "x", "kids": [{"share": 0.5, "node": card("a")}, {"share": 0.5, "node": card("b")}]});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": {"root": pair}, "leader": "a", "lastCard": 2, "focusedId": "a"}},
                {"id": "s2", "title": "space 2", "layout": {"state": {"root": card("far")}, "leader": "far", "lastCard": 1, "focusedId": "far"}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// Writes are the arguments of the calls `workspace` that the host of a window received.
type Writes = Arc<Mutex<Vec<Value>>>;

/// open opens a window of 1200 by 800 whose shell shows model and calls a host that answers every call with null and keeps the
/// argument of each call `workspace` in the writes that it returns, and draws a frame.
fn open(
    app: &mut TestAppContext,
    model: Model,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext, Writes) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let writes = Writes::default();
    let kept = writes.clone();
    let calls: Calls = Arc::new(move |name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "workspace" => {
            kept.lock().expect("the writes").push(argument);
            Ok(Value::Null)
        }
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
    });
    let shown = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(shown, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (binder, shell, cx, writes)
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

/// run runs command with params as a press of its element does, draws the next frame and returns null, or the errors that the
/// window shows after it.
fn run(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform(command, &params, cx);
            cx.notify();
        })
    });
    redraw(cx);
    let shown: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    });
    match shown.is_empty() {
        true => Ok(Value::Null),
        false => Err(shown.join("; ")),
    }
}

/// text reads the status core.text of the window.
fn text(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.text"}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.text: {refusal:?}"))
}

/// press presses the pointer at the point at of the window and lets it go, and draws the next frame.
fn press(cx: &mut VisualTestContext, at: gpui_kit::Point<Pixels>) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    redraw(cx);
}

/// cards returns the drawn rectangles of the cards of the last frame from left to right.
fn cards(binder: &Binder) -> Vec<Bounds<Pixels>> {
    let mut drawn: Vec<Bounds<Pixels>> = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.card")
        .filter_map(|element| element.bounds)
        .collect();
    drawn.sort_by(|one, other| f32::from(one.origin.x).total_cmp(&f32::from(other.origin.x)));
    drawn
}

/// stored returns the stored textSize of the card id of the space s1.
fn stored(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    cx.update(|_, cx| {
        let record = &shell.read(cx).model().projects[0].record;
        let kids = record["spaces"][0]["layout"]["state"]["root"]["kids"].clone();
        kids.as_array()
            .into_iter()
            .flatten()
            .find(|kid| kid["node"]["card"] == id)
            .map(|kid| kid["node"]["data"]["textSize"].clone())
            .unwrap_or(Value::Null)
    })
}

#[test]
fn the_focused_card_is_the_scope_until_a_press_and_a_card_factor_is_stored_in_its_data() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx, writes) = open(&mut app, model());
    assert_eq!(
        text(&shell, cx),
        json!({"scope": {"kind": "card", "card": "a"}, "frame": 1.0, "cards": {"a": 1.0, "b": 1.0}})
    );
    assert_eq!(
        run(&shell, cx, "core.text.larger", json!({})),
        Ok(Value::Null)
    );
    assert_eq!(stored(&shell, cx, "a"), json!(1.1));
    let written = writes
        .lock()
        .expect("the writes")
        .iter()
        .any(|write| write.to_string().contains(r#""textSize":1.1"#));
    assert!(written, "the host stores the layout with the card factor");
    let drawn = cards(&binder);
    assert_eq!(drawn.len(), 2, "the two cards of the space are drawn");
    press(cx, drawn[1].center());
    assert_eq!(
        text(&shell, cx)["scope"],
        json!({"kind": "card", "card": "b"}),
        "a press on card b makes it the scope"
    );
    run(&shell, cx, "core.text.smaller", json!({})).expect("core.text.smaller");
    assert_eq!(
        text(&shell, cx),
        json!({"scope": {"kind": "card", "card": "b"}, "frame": 1.0, "cards": {"a": 1.1, "b": 0.9}})
    );
    // The gap between the two cards is inside the plane and in no card.
    let gap = point(
        (drawn[0].right() + drawn[1].left()) / 2.,
        drawn[0].center().y,
    );
    press(cx, gap);
    assert_eq!(
        text(&shell, cx)["scope"],
        json!({"kind": "card", "card": "b"}),
        "a press on the gap leaves the scope"
    );
    run(&shell, cx, "core.text.reset", json!({})).expect("core.text.reset");
    assert_eq!(
        stored(&shell, cx, "b"),
        json!(1.0),
        "a reset sets the card factor 1"
    );
}

#[test]
fn a_press_on_the_frame_makes_the_frame_the_scope_whose_factor_is_the_common_setting() {
    let mut app = TestAppContext::single();
    let (_, shell, cx, _) = open(&mut app, model());
    press(cx, point(px(600.), px(4.)));
    assert_eq!(text(&shell, cx)["scope"], json!({"kind": "frame"}));
    run(&shell, cx, "core.text.larger", json!({})).expect("core.text.larger");
    run(&shell, cx, "core.text.larger", json!({})).expect("core.text.larger");
    assert_eq!(
        text(&shell, cx),
        json!({"scope": {"kind": "frame"}, "frame": 1.25, "cards": {"a": 1.0, "b": 1.0}})
    );
    let common = cx.update(|_, cx| shell.read(cx).model().common.get("textSize").cloned());
    assert_eq!(
        common,
        Some(json!(1.25)),
        "the frame factor is the common setting textSize"
    );
    run(&shell, cx, "core.text.reset", json!({})).expect("core.text.reset");
    assert_eq!(text(&shell, cx)["frame"], json!(1.0));
}

#[test]
fn the_ends_of_the_steps_leave_the_factor_unchanged() {
    let mut app = TestAppContext::single();
    let mut model = model();
    model.common.insert("textSize".into(), json!(3));
    model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"][0]["node"]["data"]["textSize"] =
        json!(0.5);
    let (_, shell, cx, _) = open(&mut app, model);
    run(&shell, cx, "core.text.smaller", json!({})).expect("core.text.smaller");
    assert_eq!(
        stored(&shell, cx, "a"),
        json!(0.5),
        "reducing at 0.5 leaves the card factor"
    );
    press(cx, point(px(600.), px(4.)));
    run(&shell, cx, "core.text.larger", json!({})).expect("core.text.larger");
    assert_eq!(
        text(&shell, cx)["frame"],
        json!(3.0),
        "enlarging at 3 leaves the frame factor"
    );
}

#[test]
fn a_pressed_card_stops_being_the_scope_when_it_leaves_the_layout_or_its_space_is_not_shown() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx, _) = open(&mut app, model());
    press(cx, cards(&binder)[1].center());
    run(&shell, cx, "core.card.focus", json!({"card": "a"})).expect("core.card.focus");
    assert_eq!(
        text(&shell, cx)["scope"],
        json!({"kind": "card", "card": "b"}),
        "a focus without a press leaves the scope"
    );
    run(&shell, cx, "core.card.close", json!({"card": "b"})).expect("core.card.close");
    assert_eq!(
        text(&shell, cx)["scope"],
        json!({"kind": "card", "card": "a"}),
        "the focused card is the scope again"
    );
    press(cx, cards(&binder)[0].center());
    run(&shell, cx, "core.space.activate", json!({"id": "s2"})).expect("core.space.activate s2");
    assert_eq!(
        text(&shell, cx)["scope"],
        json!({"kind": "card", "card": "far"})
    );
    run(&shell, cx, "core.space.activate", json!({"id": "s1"})).expect("core.space.activate s1");
    run(&shell, cx, "core.card.focus", json!({"card": null})).expect("core.card.focus");
    assert_eq!(
        text(&shell, cx),
        json!({"scope": {"kind": "frame"}, "frame": 1.0, "cards": {"a": 1.0}}),
        "the press on card a ended when its space left the window, and a space without a focused card has the frame as the scope"
    );
}

#[test]
fn the_project_home_has_the_frame_as_the_scope() {
    let mut app = TestAppContext::single();
    let mut model = model();
    model.shown = None;
    let (_, shell, cx, _) = open(&mut app, model);
    assert_eq!(
        text(&shell, cx),
        json!({"scope": {"kind": "frame"}, "frame": 1.0, "cards": {}})
    );
}

#[test]
fn the_content_of_a_card_grows_with_its_card_factor() {
    let mut app = TestAppContext::single();
    let mut model = model();
    let kids = &mut model.projects[0].record["spaces"][0]["layout"]["state"]["root"]["kids"];
    for at in 0..2 {
        kids[at]["node"]["data"] = json!({"tabs": []});
    }
    kids[0]["node"]["data"]["textSize"] = json!(2);
    let (binder, _, _, _) = open(&mut app, model);
    let mut buttons: Vec<Bounds<Pixels>> = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.card.empty-add")
        .filter_map(|element| element.bounds)
        .collect();
    buttons.sort_by(|one, other| f32::from(one.origin.x).total_cmp(&f32::from(other.origin.x)));
    assert_eq!(buttons.len(), 2, "each empty card draws its button");
    assert!(
        buttons[0].size.width > buttons[1].size.width * 1.5,
        "the button of card a at factor 2 is wider than the button of card b at factor 1: {buttons:?}"
    );
}
