//! The status `core.pointer` of the gpuikit workbench, the last pointer sequence that the workbench received
//! ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)): a press increments `sequence` and the other members
//! start anew, `down`, `up` and `click` name the innermost element of the element tree of the last frame at the pointer, `unknown`
//! for a place that no element holds, a release of the primary button clicks the nearest element around the press and the release,
//! and a click is missing when the pressed element left the tree before the release.

#[path = "support/roles.rs"]
mod roles;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
    point, px, size,
};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element, Facts},
    host_calls::Calls,
    pointer::PointerSequence,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// element returns the element name of the tree of a frame at the index, whose bounds start at x, y with the width w and the
/// height h, and which an open dialog makes inert when inert is true.
fn element(name: &str, index: usize, (x, y, w, h): (f32, f32, f32, f32), inert: bool) -> Element {
    Element {
        name: name.to_string().into(),
        index,
        item: "".into(),
        bounds: Some(Bounds::new(point(px(x), px(y)), size(px(w), px(h)))),
        role: None,
        command: None,
        press: None,
        value: None,
        focused: false,
        focus: None,
        inert,
        facts: Facts::default(),
    }
}

/// at returns the place x, y of the window.
fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// The sequence names the innermost element at the pointer, clicks the nearest element around the press and the release with the
/// primary button alone, and clicks nothing when the pressed element left the tree.
#[test]
fn the_pointer_sequence_names_the_press_the_release_and_the_click() {
    let tree = vec![
        element("panel", 0, (0., 0., 400., 400.), false),
        element("button", 0, (10., 10., 100., 40.), false),
        element("button", 1, (10., 60., 100., 40.), false),
    ];
    let mut pointer = PointerSequence::default();
    assert_eq!(
        pointer.status(),
        json!({"sequence": 0, "down": null, "up": null, "pressedConnected": null, "click": null})
    );
    pointer.down(&tree, at(20., 20.));
    assert_eq!(
        pointer.status(),
        json!({"sequence": 1, "down": "button", "up": null, "pressedConnected": null, "click": null})
    );
    pointer.up(&tree, at(30., 30.), true);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 1, "down": "button", "up": "button", "pressedConnected": true, "click": "button"})
    );
    // A release on another element clicks the nearest element around both.
    pointer.down(&tree, at(20., 20.));
    pointer.up(&tree, at(20., 70.), true);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 2, "down": "button", "up": "button", "pressedConnected": true, "click": "panel"})
    );
    // A button other than the primary one clicks nothing.
    pointer.down(&tree, at(20., 20.));
    pointer.up(&tree, at(20., 20.), false);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 3, "down": "button", "up": "button", "pressedConnected": true, "click": null})
    );
    // A pressed element that left the tree before the release takes no click.
    pointer.down(&tree, at(20., 70.));
    pointer.up(&tree[..2], at(20., 70.), true);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 4, "down": "button", "up": "panel", "pressedConnected": false, "click": null})
    );
    // A place that no element holds is unknown.
    pointer.down(&tree, at(500., 500.));
    pointer.up(&tree, at(500., 500.), true);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 5, "down": "unknown", "up": "unknown", "pressedConnected": null, "click": "unknown"})
    );
    // An element behind an open dialog takes no pointer, though an element of the dialog does.
    let behind = vec![
        element("panel", 0, (0., 0., 400., 400.), true),
        element("dialog", 0, (100., 100., 200., 200.), false),
    ];
    pointer.down(&behind, at(20., 20.));
    pointer.up(&behind, at(150., 150.), true);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 6, "down": "unknown", "up": "dialog", "pressedConnected": null, "click": "unknown"})
    );
}

/// row returns the element name of a keyed list at the index whose item is the key of its row, with the bounds of [element].
fn row(name: &str, index: usize, item: &str, bounds: (f32, f32, f32, f32)) -> Element {
    Element {
        item: item.to_string().into(),
        ..element(name, index, bounds, false)
    }
}

/// A press on a row of a keyed list identifies the row by its item, as page and mygo key the row, not by its index: a list that
/// changes between the press and the release keeps the pressed row connected when the row stays at another index, and loses it
/// when another row takes its index.
#[test]
fn the_pointer_sequence_identifies_a_pressed_row_by_its_item() {
    let panel = element("panel", 0, (0., 0., 400., 400.), false);
    let tree = vec![
        panel.clone(),
        row("row", 0, "a", (10., 10., 100., 40.)),
        row("row", 1, "b", (10., 60., 100., 40.)),
    ];
    let mut pointer = PointerSequence::default();
    // The row a leaves the list, the row b moves to index 0 under the pointer: b stays pressed and takes the click.
    pointer.down(&tree, at(20., 70.));
    let moved = vec![panel.clone(), row("row", 0, "b", (10., 60., 100., 40.))];
    pointer.up(&moved, at(20., 70.), true);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 1, "down": "row", "up": "row", "pressedConnected": true, "click": "row"})
    );
    // The row a leaves the list and the row c takes index 1 under the pointer: the pressed row b left the tree.
    pointer.down(&tree, at(20., 70.));
    let replaced = vec![
        panel,
        row("row", 0, "a", (10., 10., 100., 40.)),
        row("row", 1, "c", (10., 60., 100., 40.)),
    ];
    pointer.up(&replaced, at(20., 70.), true);
    assert_eq!(
        pointer.status(),
        json!({"sequence": 2, "down": "row", "up": "row", "pressedConnected": false, "click": null})
    );
}

/// model returns the model of the window main that shows the project p, whose space s1 holds the card main with one tab of plain.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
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
                "state": {"root": {"card": "main", "data": {"activeId": "t-main", "tabs": [
                    {"id": "t-main", "plugin": "plain", "title": "main", "origin": {"directory": null}},
                ]}}},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows the model, calls a host that answers every call with null and draws a
/// frame.
fn open(app: &mut TestAppContext) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(move |name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        _ => Ok(Value::Null),
    });
    let shown = binder.clone();
    let model = model();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(shown, model, calls, window, cx));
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

/// status reads the status `core.pointer` of the window: its value, or the message of its refusal.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Result<Value, String> {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.pointer"}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
}

/// A press and a release of the primary button on an element of the window that runs no press name that element as the target
/// of the press, the release and the click.
#[test]
fn a_press_on_an_element_of_the_window_is_the_pointer_sequence() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx) = open(&mut app);
    let tree = binder.tree();
    // The target is an element without a press whose centre no element drawn after it holds.
    let (name, centre) = tree
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, element)| !element.inert && element.press.is_none())
        .find_map(|(at, element)| {
            let centre = element.bounds?.center();
            let covered = tree[at + 1..]
                .iter()
                .any(|later| later.bounds.is_some_and(|bounds| bounds.contains(&centre)));
            (!covered).then(|| (element.name.to_string(), centre))
        })
        .expect("an element of the window without a press");
    cx.simulate_mouse_down(centre, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(centre, MouseButton::Left, Modifiers::none());
    redraw(cx);
    assert_eq!(
        status(&shell, cx),
        Ok(
            json!({"sequence": 1, "down": name, "up": name, "pressedConnected": true, "click": name})
        )
    );
}
