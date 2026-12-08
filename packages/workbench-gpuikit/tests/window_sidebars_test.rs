//! The window arranges the fixed window sidebars of the shown space after each frame: the sides that have a choice and whose switch
//! is on hold a sidebar at the border of the plane, at its stored size or else at `sidebarWidth`, the layout and its size records are
//! stored through the host, and a switch that turns off withdraws its sidebar and keeps its size
//! ([fixed placement and persistence](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// model returns the model of a window that shows the project p, whose active space holds the card a with the tab a1, and whose
/// common settings hold the set s1 of the layout tabs, linked to the left side.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": r#"<path d="M2 2h12"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert(
        "sets".into(),
        json!([{"id": "s1", "title": "Files", "sections": [], "layout": "tabs"}]),
    );
    model.common.insert(
        "links".into(),
        json!([{"place": "left", "plugin": null, "set": "s1"}]),
    );
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [
                    {"id": "a1", "plugin": "notes", "title": "Notes", "origin": {"directory": null}},
                ]}}},
                "leader": "a", "lastCard": 1, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// Made records the name and the argument of each host call.
type Made = Arc<Mutex<Vec<(String, Value)>>>;

/// open opens a window of width by 800 whose shell shows model and calls a host that records each call and answers it with null,
/// draws its frames and returns the binder, the shell, the window and the record of the calls.
fn open(
    app: &mut TestAppContext,
    model: Model,
    width: f32,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext, Made) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let made: Made = Arc::new(Mutex::new(Vec::new()));
    let calls: Calls = Arc::new({
        let made = made.clone();
        move |name, argument| {
            made.lock()
                .unwrap()
                .push((name.to_string(), argument.clone()));
            match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
                _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
            }
        }
    });
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(width), px(800.)));
    redraw(cx);
    (binder, shell, cx, made)
}

/// redraw draws frames until the window has no pending work: an arrangement after a frame draws the next one.
fn redraw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
}

/// layout returns the stored layout of the shown space.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
}

/// node returns the stored node of the card id in node, or null.
fn node(node: &Value, id: &str) -> Value {
    if node["card"] == id {
        return node.clone();
    }
    node["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|kid| self::node(&kid["node"], id))
        .find(|found| !found.is_null())
        .unwrap_or(Value::Null)
}

/// drawn returns the number of the elements name that the last frame drew.
fn drawn(binder: &Binder, name: &str) -> usize {
    binder
        .tree()
        .iter()
        .filter(|element| element.name == name && element.bounds.is_some())
        .count()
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
fn a_side_with_a_choice_and_its_switch_on_holds_a_fixed_sidebar_at_the_border_of_the_plane() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx, made) = open(&mut app, model(), 1200.);
    let stored = layout(&shell, cx);
    let left = node(&stored["state"]["root"], "left");
    assert_eq!(
        (&left["fixed"], left["width"].as_f64()),
        (&json!(true), Some(190.)),
        "the left sidebar is fixed at sidebarWidth: {stored}"
    );
    assert_eq!(
        stored["state"]["root"]["kids"][0]["node"]["card"], "left",
        "the left sidebar stands at the left border: {stored}"
    );
    assert_eq!(
        node(&stored["state"]["root"], "right"),
        Value::Null,
        "a side without a choice holds no sidebar"
    );
    assert_eq!(
        stored["windowSidebars"]["left"]["width"].as_f64(),
        Some(190.)
    );
    let writes = made
        .lock()
        .unwrap()
        .iter()
        .filter(|(name, argument)| name == "workspace" && argument["kind"] == "patch")
        .count();
    assert_eq!(writes, 1, "the arrangement stores the layout once");
    assert_eq!(drawn(&binder, "core.sidebar.head"), 1);
    assert_eq!(
        drawn(&binder, "core.card"),
        2,
        "the card a and the left sidebar"
    );
    assert_eq!(failures(&shell, cx), []);

    // The switch of the side withdraws the sidebar and keeps its size.
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.sidebar.toggle", &json!({"side": "left"}), cx);
            cx.notify();
        })
    });
    redraw(cx);
    let stored = layout(&shell, cx);
    assert_eq!(
        node(&stored["state"]["root"], "left"),
        Value::Null,
        "{stored}"
    );
    assert_eq!(
        stored["windowSidebars"]["left"]["width"].as_f64(),
        Some(190.)
    );
    assert_eq!(drawn(&binder, "core.sidebar.head"), 0);
    assert_eq!(failures(&shell, cx), []);
}

/// show_left opens a window of width by 800 whose left switch is off and whose active space records the left sidebar at 400 px, then
/// turns the switch on, so the left sidebar is inserted on the plane of that window, and returns the binder, the shell and the window.
fn show_left(
    app: &mut TestAppContext,
    width: f32,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    let mut model = model();
    model.common.insert("left".into(), json!(false));
    model.projects[0].record["spaces"][0]["layout"]["windowSidebars"] =
        json!({"left": {"width": 400}});
    let (binder, shell, cx, _) = open(app, model, width);
    assert_eq!(
        node(&layout(&shell, cx)["state"]["root"], "left"),
        Value::Null,
        "the switch of the left side is off"
    );
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.sidebar.toggle", &json!({"side": "left"}), cx);
            cx.notify();
        })
    });
    redraw(cx);
    (binder, shell, cx)
}

/// card_widths returns the width of each card that the last frame drew, from the left.
fn card_widths(binder: &Binder) -> Vec<f32> {
    let mut cards: Vec<(f32, f32)> = binder
        .tree()
        .iter()
        .filter(|element| element.name == "core.card")
        .filter_map(|element| element.bounds)
        .map(|bounds| (f32::from(bounds.origin.x), f32::from(bounds.size.width)))
        .collect();
    cards.sort_by(|a, b| a.0.total_cmp(&b.0));
    cards.into_iter().map(|(_, width)| width).collect()
}

#[test]
fn a_stored_size_that_the_plane_draws_smaller_stands_at_the_largest_size_that_the_plane_draws() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = show_left(&mut app, 560.);
    let stored = layout(&shell, cx);
    let widths = card_widths(&binder);
    let kept = stored["windowSidebars"]["left"]["width"]
        .as_f64()
        .expect("the record of the left sidebar");
    assert!(
        (120. ..400.).contains(&kept) && kept.fract() == 0.,
        "the left sidebar stands at a whole px size from sidebarMinWidth below its stored size: {stored}, drawn {widths:?}"
    );
    assert_eq!(
        node(&stored["state"]["root"], "left")["width"].as_f64(),
        Some(kept),
        "{stored}"
    );
    assert_eq!(
        widths.len(),
        2,
        "the left sidebar and the card a: {widths:?}"
    );
    assert!(
        (f64::from(widths[0]) - kept).abs() < 1.,
        "the plane draws the left sidebar at its record {kept}: {widths:?}"
    );
    assert_eq!(failures(&shell, cx), []);
}

#[test]
fn a_plane_that_draws_no_sidebar_from_the_minimum_skips_the_side_and_shows_the_refusal() {
    // The room of the sidebar is the plane less the card a at its minimum and the gap: a window of 560 points draws the sidebar
    // at the whole points of that room, so a window narrower by that size less sidebarMinWidth, and by one point more, leaves a
    // room below sidebarMinWidth, whatever minimum the head of the card gives.
    let room = {
        let mut probe = TestAppContext::single();
        let (binder, _, _) = show_left(&mut probe, 560.);
        card_widths(&binder)[0]
    };
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = show_left(&mut app, 560. - room + 120. - 1.);
    let stored = layout(&shell, cx);
    assert_eq!(
        node(&stored["state"]["root"], "left"),
        Value::Null,
        "{stored}"
    );
    assert_eq!(
        stored["windowSidebars"]["left"]["width"].as_f64(),
        Some(400.),
        "the skipped side keeps its record: {stored}"
    );
    assert_eq!(card_widths(&binder).len(), 1, "only the card a");
    assert_eq!(
        failures(&shell, cx),
        [(
            "window sidebars".to_string(),
            "the plane holds no window sidebar of left at 120 px or more".to_string()
        )]
    );
}
