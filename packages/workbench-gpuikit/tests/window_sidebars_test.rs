//! The window arranges the fixed window sidebars of the shown space after each frame: the sides that have a choice and whose switch
//! is on hold a sidebar at the border of the plane, at its stored size or else at `sidebarWidth`, the layout and its size records are
//! stored through the host, and a switch that turns off withdraws its sidebar and keeps its size
//! ([fixed placement and persistence](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).

#[path = "support/fonts.rs"]
mod fonts;
#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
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
                // The tab state store that the window reads when it opens is empty.
                "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
                // The tab files that the window lists when it opens are none.
                "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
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

/// A temporary plugin release folder used by a spec section fixture.
struct PluginFolder(PathBuf);

impl Drop for PluginFolder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).expect("the temporary plugin folder");
    }
}

/// section_model returns the window of [model] with the plugin fixture-parts, whose fill section marks has a caption, and whose left
/// side shows the list set s2 of that section.
fn section_model() -> (Model, PluginFolder) {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": r#"<path d="M2 2h12"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": "fixture-parts", "name": "Parts", "sections": [
            {"id": "fixture-parts.marks", "name": "표시", "composition": {"kind": "spec", "ui": "members"}, "height": "fill", "caption": true},
        ], "ui": {"vocabulary": "1.0", "surfaces": {"members": {"spec": "ui/members.json"}}}, "service": {"page": "service.html"}}),
    ];
    let mut model = model();
    model.plugins = Model::declared("main", &environment, &manifests)
        .expect("the declared model")
        .plugins;
    let id = "s1/left/fixture-parts.marks";
    model.spec_surfaces.insert(id.into(), ("fixture-parts".into(), None));
    let plugin_folder = PluginFolder(std::env::temp_dir().join(format!(
        "soksak-window-sidebar-spec-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    )));
    let spec_file = plugin_folder.0.join("ui/members.json");
    std::fs::create_dir_all(spec_file.parent().expect("the spec parent"))
        .expect("the spec folder");
    std::fs::write(
        &spec_file,
        r#"{"kind":"Text","expose":"fixture-parts.member","props":{"text":"Parts"}}"#,
    )
    .expect("the section spec");
    model.plugin_folders.insert(
        "fixture-parts".into(),
        plugin_folder.0.to_string_lossy().into_owned(),
    );
    model.common.insert(
        "sets".into(),
        json!([{"id": "s2", "title": "Parts", "sections": ["fixture-parts.marks"], "layout": "list"}]),
    );
    model.common.insert(
        "links".into(),
        json!([{"place": "left", "plugin": null, "set": "s2"}]),
    );
    (model, plugin_folder)
}

/// sidebars returns core.sidebars.
fn sidebars(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.sidebars"}), &changed)
        })
    })
    .map_err(|refusal| refusal.message)
    .expect("the status core.sidebars")
}

/// tree_model returns the window of [model] whose left side shows the list set s3 of the section fixture-tree.tree, a section of a
/// view composition.
fn tree_model() -> Model {
    let environment = json!({"workspace": {"focus": "a", "grid": {
        "root": {"card": "a", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": r#"<path d="M2 2h12"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": "fixture-tree", "name": "Tree", "sections": [
            {"id": "fixture-tree.tree", "name": "트리", "composition": {"kind": "view", "page": "tree.html"}, "height": "fill"},
        ]}),
    ];
    let mut model = model();
    model.plugins = Model::declared("main", &environment, &manifests)
        .expect("the declared model")
        .plugins;
    model.common.insert(
        "sets".into(),
        json!([{"id": "s3", "title": "Tree", "sections": ["fixture-tree.tree"], "layout": "list"}]),
    );
    model.common.insert(
        "links".into(),
        json!([{"place": "left", "plugin": null, "set": "s3"}]),
    );
    model
}

/// A section of a view composition is mounted and ready while its view lives, and reports the reason once the view stopped
/// ([statuses](../../../docs/spec/exposure.md)).
// contract: sidebars.section.live-view-is-mounted
#[test]
fn a_section_of_a_live_view_is_mounted_and_reports_the_error_of_a_stopped_one() {
    let mut app = TestAppContext::single();
    let (_, shell, cx, _) = open(&mut app, tree_model(), 1200.);
    let section = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        let section = sidebars(shell, cx)[0]["sections"][0].clone();
        json!({"id": section["id"], "mounted": section["mounted"], "phase": section["phase"], "error": section["error"]})
    };
    assert_eq!(
        section(&shell, cx),
        json!({"id": "fixture-tree.tree", "mounted": true, "phase": "ready", "error": null})
    );
    let stopped = json!({"surface": "s1/left/fixture-tree.tree", "plugin": "fixture-tree", "reason": "the view stopped"});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_stopped(&stopped, cx)));
    redraw(cx);
    assert_eq!(
        section(&shell, cx),
        json!({"id": "fixture-tree.tree", "mounted": false, "phase": "error", "error": "the view stopped"})
    );
}

/// `core.grid` lists a fixed window sidebar with the cards of the plane, without a tab, a status text or a pane
/// ([fixed placement](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).
// contract: grid.window-sidebar.is-a-card-without-a-status
#[test]
fn core_grid_lists_the_window_sidebar_without_a_status() {
    let mut app = TestAppContext::single();
    let (_, shell, cx, _) = open(&mut app, tree_model(), 1200.);
    let changed: Changed = Rc::new(|_, _| {});
    let grid = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.grid"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.grid");
    let cards: Vec<Value> = grid["cards"]
        .as_array()
        .expect("the cards")
        .iter()
        .map(|card| json!({"id": card["id"], "fixed": card["fixed"], "status": card["status"], "tabs": card["tabs"].as_array().map(Vec::len), "active": card["active"]}))
        .collect();
    assert_eq!(
        cards,
        [
            json!({"id": "left", "fixed": true, "status": null, "tabs": 0, "active": null}),
            json!({"id": "a", "fixed": false, "status": cards[1]["status"], "tabs": 1, "active": "a1"}),
        ]
    );
    assert!(cards[1]["status"].is_string(), "{}", cards[1]);
}

/// A window sidebar reports its spec section mounted when the spec loads; spec sections draw in the native renderer and do not use a
/// view seat ([sections](../../../docs/spec/plugins.md#sections),
/// [spec surfaces](../../../docs/spec/spec-renderer.md#seats-without-a-view)).
#[test]
fn a_window_sidebar_draws_the_sections_of_its_set_and_keeps_them_hidden_when_its_switch_hides_it() {
    let mut app = TestAppContext::single();
    let (model, _plugin_folder) = section_model();
    let (binder, shell, cx, made) = open(&mut app, model, 1200.);
    let surface = "s1/left/fixture-parts.marks";
    let service = json!({
        "surface": "service/main/fixture-parts",
        "plugin": "fixture-parts",
        "generation": 1,
        "id": 1,
        "command": "ui.on",
        "params": {},
    });
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&service, cx)));
    redraw(cx);
    let state_call = json!({
        "surface": "service/main/fixture-parts",
        "plugin": "fixture-parts",
        "generation": 1,
        "id": 2,
        "command": "ui.state",
        "params": {"surface": surface, "revision": 1, "state": {}, "lists": {}},
    });
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&state_call, cx)));
    redraw(cx);
    assert!(
        made.lock().unwrap().iter().any(|(name, argument)| {
            name == "viewReply"
                && argument["id"] == 2
                && argument["result"]["outcome"] == "applied"
        }),
        "the service state mounted the spec tree"
    );
    let mut reported = sidebars(&shell, cx);
    reported[0]
        .as_object_mut()
        .expect("a sidebar is an object")
        .remove("rect");
    assert_eq!(
        reported,
        json!([{
            "sidebar": "left", "set": "s2", "layout": "list", "orientation": "vertical", "tab": null, "card": null,
            "surface": null, "placement": "window", "plugin": null, "side": "left",
            "sections": [{"id": "fixture-parts.marks", "name": "표시", "surfaceId": surface, "surface": null,
                "height": "fill", "mounted": true, "phase": "ready", "error": null, "clipped": false}],
        }])
    );
    let tree = binder.tree();
    let bounds = |name: &str, item: &str| {
        tree.iter()
            .find(|element| element.name == name && element.item.as_ref() == item)
            .and_then(|element| element.bounds)
            .unwrap_or_else(|| panic!("no bounds for {name} item {item}"))
    };
    let member = tree
        .iter()
        .find(|element| element.name == "fixture-parts.member")
        .and_then(|element| element.bounds)
        .unwrap_or_else(|| {
            panic!(
                "no bounds for fixture-parts.member; tree={:?}",
                tree.iter()
                    .map(|element| (element.name.to_string(), element.item.to_string(), element.bounds))
                    .collect::<Vec<_>>()
            )
        });
    let head = bounds("core.sidebar.head", "left");
    let sidebar = bounds("core.card", "left");
    assert!(
        member.origin.y > head.origin.y + head.size.height,
        "the spec section stands below the sidebar head: member={member:?}, head={head:?}"
    );
    assert!(
        member.origin.x >= sidebar.origin.x
            && member.origin.y >= sidebar.origin.y
            && member.origin.x + member.size.width <= sidebar.origin.x + sidebar.size.width
            && member.origin.y + member.size.height <= sidebar.origin.y + sidebar.size.height,
        "the spec element lies inside the sidebar: member={member:?}, sidebar={sidebar:?}"
    );
    assert_eq!(drawn(&binder, "core.sidebar.section.header"), 1);
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().spec_surfaces.get(surface).cloned()),
        Some(("fixture-parts".into(), None)),
        "the section spec has mounted successfully"
    );
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.sidebar.toggle", &json!({"side": "left"}), cx);
            cx.notify();
        })
    });
    redraw(cx);
    assert_eq!(sidebars(&shell, cx), json!([]));
    let hidden_member = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "fixture-parts.member");
    let hidden_member_bounds = hidden_member.as_ref().and_then(|element| element.bounds);
    assert!(
        hidden_member_bounds.is_none_or(|bounds| {
            bounds.size.width == px(0.) || bounds.size.height == px(0.)
        }),
        "the hidden section spec is not drawn: {hidden_member_bounds:?}"
    );
    assert_eq!(
        cx.update(|_, cx| shell.read(cx).model().spec_surfaces.get(surface).cloned()),
        Some(("fixture-parts".into(), None)),
        "the hidden section spec remains mounted"
    );
    assert_eq!(failures(&shell, cx), []);
}

/// The window sidebars stand among the cards in the reading order of their places, which sidebarOrder lays out: with right and left
/// first they span the plane and bottom and top stand between them, so the heads and the window entries of core.sidebars stand left,
/// top, right, bottom ([example model](../../../docs/spec/example-model.md#example-model), [groups](../../../docs/spec/groups.md#model)).
// contract: layout.window-sidebar.reading-order
#[test]
fn the_window_sidebars_stand_in_the_reading_order_of_their_places() {
    let mut app = TestAppContext::single();
    let mut model = model();
    let sides = ["right", "left", "bottom", "top"];
    for side in sides {
        model.common.insert(side.into(), json!(true));
    }
    model.common.insert("sidebarOrder".into(), json!(sides));
    model.common.insert(
        "links".into(),
        json!(sides.map(|side| json!({"place": side, "plugin": null, "set": "s1"}))),
    );
    let (binder, shell, cx, _) = open(&mut app, model, 1200.);
    let want = ["left", "top", "right", "bottom"];
    let reported: Vec<Value> = sidebars(&shell, cx)
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|sidebar| sidebar["placement"] == "window")
        .collect();
    let ids: Vec<Value> = reported
        .iter()
        .map(|sidebar| sidebar["sidebar"].clone())
        .collect();
    assert_eq!(ids, want.map(|side| json!(side)), "core.sidebars");
    // Each head stands right above the set of its sidebar, whose rectangle core.sidebars reports.
    let near = |a: f64, b: f32| (a - f64::from(b)).abs() < 0.5;
    let heads: Vec<Value> = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.sidebar.head")
        .filter_map(|element| element.bounds)
        .map(|head| {
            reported
                .iter()
                .find(|sidebar| {
                    let rect = &sidebar["rect"];
                    near(
                        rect["x"].as_f64().unwrap_or(f64::NAN),
                        f32::from(head.origin.x),
                    ) && near(
                        rect["y"].as_f64().unwrap_or(f64::NAN),
                        f32::from(head.origin.y + head.size.height),
                    )
                })
                .map_or(Value::Null, |sidebar| sidebar["sidebar"].clone())
        })
        .collect();
    assert_eq!(
        heads,
        want.map(|side| json!(side)),
        "the heads in the element tree"
    );
}

/// A side whose links give no set for the focused card holds no window sidebar: a plugin window link of another plugin than the one of
/// the focused card leaves the left side without a set, so the window draws no sidebar there, the card a takes the whole plane and
/// `core.sidebars` reports no left sidebar, as the room design shows no window sidebar beside the room card
/// ([fixed placement](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).
#[test]
fn a_side_without_a_set_for_the_focused_card_holds_no_window_sidebar() {
    let (mut app, fonts) = fonts::app(&[]);
    let mut model = model();
    model.common.insert(
        "links".into(),
        json!([{"place": "window-left", "plugin": "other", "set": "s1"}]),
    );
    let (binder, shell, cx, _) = open(&mut app, model, 1200.);
    assert!(
        !fonts.laid("세트 없음 — 설정 › 작업 공간에서 고른다"),
        "the window shows where a set is chosen"
    );
    let heads = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.sidebar.head")
        .count();
    assert_eq!(heads, 0, "the left side without a set draws a head");
    let reported = sidebars(&shell, cx);
    assert!(
        reported
            .as_array()
            .into_iter()
            .flatten()
            .all(|sidebar| sidebar["sidebar"] != "left"),
        "core.sidebars reports the left side without a set: {reported}"
    );
    let card = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.card")
        .and_then(|element| element.bounds)
        .expect("the card a");
    let stage = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.plane")
        .and_then(|element| element.bounds)
        .expect("the plane");
    assert_eq!(
        card.origin.x, stage.origin.x,
        "the card a does not start at the left edge of the plane"
    );
}

/// The rail outline that the plane draws around the focused card and the window sidebar that its plugin overrides is the outline that
/// `core.rail` reports: one group of the card a and the sidebar left with their rectangles, and its path as the path of the status
/// ([override context and rail border](../../../docs/spec/external-sidebars.md#override-context-and-rail-border)).
#[test]
fn core_rail_reports_the_rail_outline_that_the_plane_draws() {
    let mut app = TestAppContext::single();
    let mut model = model();
    model.common.insert(
        "links".into(),
        json!([{"place": "window-left", "plugin": "notes", "set": "s1"}]),
    );
    let (_, shell, cx, _) = open(&mut app, model, 1200.);
    let changed: Changed = Rc::new(|_, _| {});
    let rail = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.rail"}), &changed)
            })
        })
        .map_err(|refusal| refusal.message)
        .expect("the status core.rail");
    let groups = rail["groups"].as_array().cloned().unwrap_or_default();
    assert_eq!(groups.len(), 1, "one rail group: {rail}");
    assert_eq!(
        (&groups[0]["card"], &groups[0]["sidebars"]),
        (&json!("a"), &json!(["left"])),
        "the group joins the card a with the left sidebar: {rail}"
    );
    assert_eq!(
        groups[0]["rects"].as_array().map(Vec::len),
        Some(2),
        "{rail}"
    );
    let path = rail["path"].as_str().unwrap_or_default();
    assert!(path.starts_with('M'), "the drawn path is reported: {rail}");
    assert_eq!(groups[0]["path"], json!(path), "{rail}");
}
