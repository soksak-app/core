//! The text size of the views of the gpuikit workbench ([rendering](../../../docs/spec/text-size.md#rendering)): the view call
//! `runtime.textSize.read` answers the frame factor multiplied by the card factor of the card that holds the tab of the view, the
//! card of the covered tab for a tab overlay and the home card for the tab of a layer with a home, and the frame factor for the tab
//! of a layer without a home and its overlays; a view of a space off the screen reads the stored factor of its card, and the frame
//! factor for a stored layer without a home. `runtime.textSize.on` sends the event `textSize` with the new scale through `viewEvent`
//! when the setting `textSize` or the card factor changes the scale of the view. The page and the mygo workbenches answer the same
//! (test/layer-overlays.test.mjs, tests/layer_overlays_test.go).

#[path = "support/plugin_state.rs"]
mod plugin_state;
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

/// tab returns the stored tab id of notes.
fn tab(id: &str) -> Value {
    json!({"id": id, "plugin": "notes", "title": id, "role": null, "origin": {"directory": "/work"}})
}

/// layer returns the stored tab id of notes as the tab of a layer, shown as shown.
fn layer(id: &str, shown: bool) -> Value {
    let mut layer = tab(id);
    layer["layer"] =
        json!({"frame": {"x": 40., "y": 50., "width": 360., "height": 240.}, "shown": shown});
    layer
}

/// model returns the window main that shows the project p with the frame factor 1.25: its active space s1 holds the card a with
/// the card factor 1.5, which selects a1 and holds the tab l1 of a closed layer with the home a, and the layer l2 without a home;
/// its space s2, off the screen, holds the card far with the card factor 2 and the tab f1, and the layer l3 without a home.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let manifests = vec![json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"presentations": ["tab", "layer"], "composition": {"kind": "view", "page": "index.html"}},
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert("textSize".into(), json!(1.25));
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {
                    "state": {"root": {"card": "a", "data": {"activeId": "a1", "textSize": 1.5, "tabs": [tab("a1"), layer("l1", false)]}}},
                    "layers": [layer("l2", true)],
                    "leader": "a", "lastCard": 1, "focusedId": "a",
                }},
                {"id": "s2", "title": "space 2", "layout": {
                    "state": {"root": {"card": "far", "data": {"activeId": "f1", "textSize": 2, "tabs": [tab("f1")]}}},
                    "layers": [layer("l3", true)],
                    "leader": "far", "lastCard": 1, "focusedId": "far",
                }},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws frames
/// until its calls have run.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Record) {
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
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let model = model();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record)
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

/// view_call sends the view call command from the view of surface of generation 2 with the id id and returns the result or the
/// error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    surface: &str,
    id: u64,
    command: &str,
) -> Result<Value, String> {
    let call = json!({"surface": surface, "plugin": "notes", "generation": 2, "id": id, "command": command});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    settle(cx);
    let reply = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .rev()
        .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
        .map(|(_, argument)| argument.clone())
        .unwrap_or_else(|| panic!("no reply to the view call {id}"));
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
        None => Ok(reply["result"].clone()),
    }
}

/// larger runs core.text.larger on the scope of the window and draws frames until its calls have run.
fn larger(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.text.larger", &json!({}), cx);
            cx.notify();
        })
    });
    settle(cx);
}

/// scales returns `(surface, generation, scale)` of each event `textSize` that the window sent through `viewEvent`, in their order.
fn scales(record: &Record) -> Vec<(Value, Value, Value)> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, argument)| name == "viewEvent" && argument["event"] == "textSize")
        .map(|(_, argument)| {
            (
                argument["surface"].clone(),
                argument["generation"].clone(),
                argument["data"].clone(),
            )
        })
        .collect()
}

#[test]
fn a_view_reads_the_factor_of_its_card_or_the_frame_factor_where_no_card_holds_it() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let reads = [
        // A tab of a card and the tab of a layer with that home read the effective factor of the card.
        ("a1", Ok(json!(1.875))),
        ("l1", Ok(json!(1.875))),
        ("overlay/l1/lens.gui", Ok(json!(1.875))),
        // The tab of a layer without a home and its overlay read the frame factor.
        ("l2", Ok(json!(1.25))),
        ("overlay/l2/lens.gui", Ok(json!(1.25))),
        // A view off the screen reads the stored factor of its card, and the frame factor for a layer without a home.
        ("f1", Ok(json!(2.5))),
        ("l3", Ok(json!(1.25))),
        ("overlay/l3/lens.gui", Ok(json!(1.25))),
        (
            "nowhere",
            Err("surface nowhere is not in the layout".to_string()),
        ),
    ];
    for (id, (surface, expected)) in (1..).zip(reads) {
        assert_eq!(
            view_call(&shell, cx, &record, surface, id, "runtime.textSize.read"),
            expected,
            "runtime.textSize.read of {surface}"
        );
    }
}

#[test]
fn a_following_view_receives_each_change_of_its_scale() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    assert_eq!(
        view_call(&shell, cx, &record, "a1", 1, "runtime.textSize.on"),
        Ok(Value::Null)
    );
    assert_eq!(
        view_call(&shell, cx, &record, "l2", 2, "runtime.textSize.on"),
        Ok(Value::Null)
    );
    assert_eq!(
        scales(&record),
        vec![],
        "a frame that changes no scale sends none"
    );
    // The focused card a is the scope: its card factor 1.5 becomes 1.75, which changes a1 and leaves l2.
    larger(&shell, cx);
    assert_eq!(
        scales(&record),
        vec![(json!("a1"), json!(2), json!(2.1875))],
        "a change of the card factor"
    );
    // A press on the frame makes the frame the scope: the setting textSize 1.25 becomes 1.5, which changes both.
    let top = point(px(600.), px(4.));
    cx.simulate_mouse_down(top, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(top, MouseButton::Left, Modifiers::none());
    settle(cx);
    larger(&shell, cx);
    let mut changed = scales(&record);
    changed.sort_by_key(|(surface, _, _)| surface.to_string());
    assert_eq!(
        changed,
        vec![
            (json!("a1"), json!(2), json!(2.1875)),
            (json!("a1"), json!(2), json!(2.625)),
            (json!("l2"), json!(2), json!(1.5)),
        ],
        "a change of the setting textSize"
    );
    assert_eq!(
        view_call(&shell, cx, &record, "l2", 3, "runtime.textSize.read"),
        Ok(json!(1.5))
    );
}
