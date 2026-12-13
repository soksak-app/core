//! The choices of an owned group ([owned groups](../../../docs/spec/groups.md#owned-groups)): `core.group.choices` from the owner tab
//! stores the choices and the choice of its group, the group header draws them as a Segmented of `core.group.choice` segments, and
//! `core.group.choice`, which a press of a segment runs, stores nothing and sends `group-choice` to the owner view that subscribed to
//! it. The page and the workbench of the mygo host run the same statements (contract `layout.group-choice.owner`).

#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, Pixels, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    declarations::declarations,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// TERM is the plugin of the new member card, and PLAIN the plugin of the tabs of the cards a and b.
const TERM: &str = "term";
const PLAIN: &str = "plain";

/// OWNER is the tab of card a that owns the group Room, and OTHER the tab of card b.
const OWNER: &str = "tab-aaaaa1";
const OTHER: &str = "tab-aaaaa2";

/// tab returns the stored tab id of plugin.
fn tab(id: &str, plugin: &str) -> Value {
    json!({"id": id, "plugin": plugin, "title": format!("tab {id}"), "origin": {"directory": null}})
}

/// model returns the model of the window main that shows the project p, whose space s1 holds the card a, of 0.3 of the plane, with
/// the tab [OWNER] beside the card b, of 0.7, with the tab [OTHER].
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": PLAIN, "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": TERM, "name": "Term", "mark": "T", "icon": r#"<path d="M2 2h12"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
        json!({"id": PLAIN, "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let root = json!({"cut": "x", "kids": [
        {"share": 0.3, "node": {"card": "a", "data": {"activeId": OWNER, "tabs": [tab(OWNER, PLAIN)]}}},
        {"share": 0.7, "node": {"card": "b", "data": {"activeId": OTHER, "tabs": [tab(OTHER, PLAIN)]}}},
    ]});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {"state": {"root": root}, "leader": "a", "lastCard": 1, "focusedId": "a"}}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows the model, records each host call into the returned record, answers every
/// call with null and draws a frame.
fn open(app: &mut TestAppContext) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext, Record) {
    open_model(app, model())
}

/// open_model opens the window of [open] with model.
fn open_model(
    app: &mut TestAppContext,
    model: Model,
) -> (Rc<Binder>, Entity<Shell>, &mut VisualTestContext, Record) {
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
            _ => Ok(Value::Null),
        }
    });
    let shown = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(shown, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (binder, shell, cx, record)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
    }
    cx.run_until_parked();
}

/// called returns the arguments of the host calls name in their order.
fn called(record: &Record, name: &str) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(called, _)| called == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// run_as runs command with params as a view call of the tab surface, whose caller is that surface, draws the next frame and returns
/// the answer.
fn run_as(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    surface: &str,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer_as(surface, command, &params, cx)
        })
    });
    redraw(cx);
    answered
}

/// run runs command with params as a request of the endpoint does, draws the next frame and returns the answer.
fn run(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    redraw(cx);
    answered
}

/// box_data returns the data of the box id in the stored tree node, or null when the tree holds no such box.
fn box_data(node: &Value, id: &str) -> Value {
    if node["box"] == id {
        return node["data"].clone();
    }
    if !node["inner"].is_null() {
        return box_data(&node["inner"], id);
    }
    node["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|kid| box_data(&kid["node"], id))
        .find(|data| !data.is_null())
        .unwrap_or(Value::Null)
}

/// stored returns the data of the box of the group card id in the stored layout of the shown space.
fn stored(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    let root = cx.update(|_, cx| {
        shell.read(cx).model().projects[0].record["spaces"][0]["layout"]["state"]["root"].clone()
    });
    box_data(&root, id)
}

/// header returns the texts of the segments `core.group.choice` that the last frame drew, or None when it drew no box
/// `core.group.choices`.
fn header(binder: &Binder) -> Option<Vec<String>> {
    let tree = binder.tree();
    tree.iter()
        .any(|element| element.name == "core.group.choices")
        .then(|| {
            tree.iter()
                .filter(|element| element.name == "core.group.choice")
                .map(|element| element.facts.text.clone().unwrap_or_default())
                .collect()
        })
}

/// subscribe sends the view call `runtime.native.on {name: "group-choice"}` of the view of the tab surface and returns the error
/// message of its reply, or Ok.
fn subscribe(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    surface: &str,
) -> Result<(), String> {
    let call = json!({"surface": surface, "plugin": PLAIN, "generation": 1, "id": 7, "command": "runtime.native.on", "params": {"name": "group-choice"}});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    redraw(cx);
    let reply = called(record, "viewReply")
        .into_iter()
        .rev()
        .find(|reply| reply["id"] == json!(7))
        .ok_or_else(|| "no reply to runtime.native.on".to_string())?;
    match reply.get("error") {
        Some(error) => Err(error["message"].as_str().unwrap_or_default().to_string()),
        None => Ok(()),
    }
}

/// asked returns the data of the events `group-choice` that the window sent to the view of the tab surface.
fn asked(record: &Record, surface: &str) -> Vec<Value> {
    called(record, "viewEvent")
        .into_iter()
        .filter(|event| event["surface"] == surface && event["event"] == "group-choice")
        .map(|event| event["data"].clone())
        .collect()
}

// contract: layout.group-choice.owner
#[test]
fn the_owner_offers_the_choices_of_its_group_and_a_press_asks_the_owner() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx, record) = open(&mut app);
    let tree = json!({"direction": "column", "children": [{"tabs": [{"tab": OTHER}]}, {"tabs": [{"plugin": TERM}]}]});
    let applied = run_as(
        &shell,
        cx,
        OWNER,
        "core.layout.apply",
        json!({"group": {"name": "Room", "card": "b"}, "tree": tree, "owner": true}),
    )
    .expect("the apply of the owner");
    let room = applied["group"].as_str().expect("the group").to_string();
    let leader = stored(&shell, cx, &room)["leader"].clone();
    let choices = json!(["탭으로", "펼치기", "레이어로"]);
    let texts = vec!["탭으로".to_string(), "펼치기".into(), "레이어로".into()];
    assert_eq!(
        run_as(
            &shell,
            cx,
            OWNER,
            "core.group.choices",
            json!({"group": room, "choices": choices, "choice": "탭으로"})
        ),
        Ok(Value::Null)
    );
    let held = json!({"name": "Room", "leader": leader, "owner": OWNER, "choices": choices, "choice": "탭으로"});
    assert_eq!(stored(&shell, cx, &room), held);
    assert_eq!(header(&binder), Some(texts.clone()));
    // The refusals of owned groups, in their order (docs/spec/groups.md#owned-groups); none changes the stored choices.
    let refusal = "choices must be two or more different names of 1 to 40 characters".to_string();
    for (caller, params, want) in [
        (
            OWNER,
            json!({"group": "a", "choices": choices, "choice": "탭으로"}),
            "card a is not a group".to_string(),
        ),
        (
            OTHER,
            json!({"group": room, "choices": choices, "choice": "탭으로"}),
            format!("group {room} belongs to {OWNER}; only its owner changes it"),
        ),
        (
            OWNER,
            json!({"group": room, "choices": ["a"], "choice": "a"}),
            refusal.clone(),
        ),
        (
            OWNER,
            json!({"group": room, "choices": ["a", "a"], "choice": "a"}),
            refusal.clone(),
        ),
        (
            OWNER,
            json!({"group": room, "choices": ["a", " b"], "choice": "a"}),
            refusal.clone(),
        ),
        (
            OWNER,
            json!({"group": room, "choices": "a", "choice": "a"}),
            refusal.clone(),
        ),
        (
            OWNER,
            json!({"group": room, "choices": choices, "choice": "x"}),
            r#"choice "x" is not one of the choices"#.to_string(),
        ),
        (
            OWNER,
            json!({"group": room, "choices": null, "choice": "x"}),
            r#"choice "x" is not one of the choices"#.to_string(),
        ),
    ] {
        assert_eq!(
            run_as(&shell, cx, caller, "core.group.choices", params.clone()),
            Err(want.clone()),
            "{params} from {caller}"
        );
        assert_eq!(stored(&shell, cx, &room), held, "the refused {want}");
    }
    // A press asks the owner and stores nothing: the owner view that subscribed to group-choice receives it.
    let choose = |choice: &str| json!({"group": room, "choice": choice});
    assert_eq!(
        run(&shell, cx, "core.group.choice", choose("펼치기")),
        Ok(Value::Null)
    );
    assert_eq!(asked(&record, OWNER), Vec::<Value>::new());
    assert_eq!(subscribe(&shell, cx, &record, OWNER), Ok(()));
    let press = binder
        .tree()
        .into_iter()
        .filter(|element| element.name == "core.group.choice")
        .find(|element| element.facts.text.as_deref() == Some("펼치기"))
        .and_then(|element| element.press)
        .expect("the press of the segment 펼치기");
    cx.update(|window, cx| press(window, cx));
    redraw(cx);
    assert_eq!(asked(&record, OWNER), vec![choose("펼치기")]);
    assert_eq!(stored(&shell, cx, &room), held);
    // A press on the pressed segment sends nothing, and the owner stores the arrangement that it made.
    assert_eq!(
        run(&shell, cx, "core.group.choice", choose("탭으로")),
        Ok(Value::Null)
    );
    assert_eq!(asked(&record, OWNER), vec![choose("펼치기")]);
    assert_eq!(
        run_as(
            &shell,
            cx,
            OWNER,
            "core.group.choices",
            json!({"group": room, "choices": choices, "choice": "펼치기"})
        ),
        Ok(Value::Null)
    );
    assert_eq!(stored(&shell, cx, &room)["choice"], "펼치기");
    for (params, want) in [
        (
            json!({"group": "a", "choice": "탭으로"}),
            "card a is not a group".to_string(),
        ),
        (
            choose("x"),
            r#"choice "x" is not one of the choices"#.to_string(),
        ),
    ] {
        assert_eq!(run(&shell, cx, "core.group.choice", params), Err(want));
    }
    // null removes the choices, and the header draws none.
    assert_eq!(
        run_as(
            &shell,
            cx,
            OWNER,
            "core.group.choices",
            json!({"group": room, "choices": null})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        stored(&shell, cx, &room),
        json!({"name": "Room", "leader": leader, "owner": OWNER})
    );
    assert_eq!(header(&binder), None);
    assert_eq!(
        run(&shell, cx, "core.group.choice", choose("탭으로")),
        Err(format!("group {room} offers no choices"))
    );
    // The release of the group removes the owner with the choices.
    run_as(
        &shell,
        cx,
        OWNER,
        "core.group.choices",
        json!({"group": room, "choices": choices, "choice": "탭으로"}),
    )
    .expect("the choices of the owner");
    run(&shell, cx, "core.tab.close", json!({"tab": OWNER})).expect("the close of the owner tab");
    assert_eq!(header(&binder), None);
    assert_eq!(
        run_as(
            &shell,
            cx,
            OTHER,
            "core.group.choices",
            json!({"group": room, "choices": choices, "choice": "탭으로"})
        ),
        Err(format!("group {room} has no owner"))
    );
    assert_eq!(
        run(&shell, cx, "core.group.choice", choose("탭으로")),
        Err(format!("group {room} has no owner"))
    );
    assert_eq!(asked(&record, OWNER), vec![choose("펼치기")]);
}

/// header_overlaps returns what the header of the group card id draws out of place in the last frame: a head button that starts before
/// the end of the choices or ends after the header, with the stage of the tools of the header.
fn header_overlaps(binder: &Binder, id: &str) -> (Vec<String>, Value) {
    let tree = binder.tree();
    let bounds_of = |name: &str| {
        tree.iter()
            .filter(|element| element.name == name)
            .find_map(|element| element.bounds)
            .unwrap_or_else(|| panic!("the frame draws no {name}"))
    };
    let (header, choices) = (
        bounds_of("core.group.header"),
        bounds_of("core.group.choices"),
    );
    let inside = |at: Pixels, from: Pixels, length: Pixels| at >= from && at <= from + length;
    let out = tree
        .iter()
        .filter(|element| {
            !matches!(
                element.name.as_ref(),
                "core.group.header"
                    | "core.group.name"
                    | "core.group.choices"
                    | "core.group.choice"
                    | "core.activity.group"
            ) && (element.name.starts_with("core.group.")
                || element.name == "core.card.tools"
                || element.name == "core.card.leader")
        })
        .filter_map(|element| Some((element.name.clone(), element.bounds?)))
        .filter(|(_, bounds)| {
            bounds.size.width > px(0.)
                && inside(bounds.center().y, header.origin.y, header.size.height)
                && inside(bounds.center().x, header.origin.x, header.size.width)
        })
        .filter(|(_, bounds)| bounds.origin.x < choices.right() || bounds.right() > header.right())
        .map(|(name, bounds)| {
            format!("{name} at {bounds:?} beside the choices {choices:?} in the header {header:?}")
        })
        .collect();
    // default: a header that reports no acts has no stage.
    let stage = binder
        .reported("core.group.header", id)
        .map_or(Value::Null, |acts| acts["tools"].clone());
    (out, stage)
}

// contract: layout.group-choice.fold
#[test]
fn the_header_fit_of_an_owned_group_counts_its_choices() {
    let mut app = TestAppContext::single();
    let (binder, shell, cx, _) = open(&mut app);
    let tree = json!({"direction": "column", "children": [{"tabs": [{"tab": OTHER}]}, {"tabs": [{"plugin": TERM}]}]});
    let applied = run_as(
        &shell,
        cx,
        OWNER,
        "core.layout.apply",
        json!({"group": {"name": "Room", "card": "b"}, "tree": tree, "owner": true}),
    )
    .expect("the apply of the owner");
    let room = applied["group"].as_str().expect("the group").to_string();
    run_as(
        &shell,
        cx,
        OWNER,
        "core.group.choices",
        json!({"group": room, "choices": ["탭으로", "펼치기", "레이어로"], "choice": "탭으로"}),
    )
    .expect("the choices of the owner");
    // From a window in which the header holds the choices and its head buttons in one row to one in which it folds them, every head
    // button stands after the choices and inside the header (docs/spec/groups.md#owned-groups).
    // host-contract.md:2557 (layout.group-choice.fold) promises the fold only for a header that holds the name and the head buttons in one
    // row but not the choices beside them. So the overlap is checked while the header is at least as wide as the choices with the head
    // gap that leads the name, the head gap before ⋯, the ⋯ button and the two paddings of the header, as the fit counts them
    // (docs/spec/groups.md#owned-groups); below that width the contract makes no promise and the loop stops.
    let d = declarations();
    let (gap, more, pad) = (
        f32::from(d.length("card-head-gap")),
        f32::from(d.length("card-button")),
        f32::from(d.length("card-head-pad")),
    );
    let mut stages = Vec::new();
    for width in (500..=1400).rev().step_by(10) {
        cx.simulate_resize(size(px(width as f32), px(800.)));
        redraw(cx);
        let (header, choices) = {
            let tree = binder.tree();
            let width_of = |name: &str| {
                f32::from(
                    tree.iter()
                        .filter(|element| element.name == name)
                        .find_map(|element| element.bounds)
                        .unwrap_or_else(|| panic!("the frame draws no {name}"))
                        .size
                        .width,
                )
            };
            (
                width_of("core.group.header"),
                width_of("core.group.choices"),
            )
        };
        if header < choices + 2. * gap + more + 2. * pad {
            break;
        }
        let (out, stage) = header_overlaps(&binder, &room);
        assert_eq!(
            out,
            Vec::<String>::new(),
            "at the window width {width} in the stage {stage}"
        );
        if !stages.contains(&stage) {
            stages.push(stage);
        }
    }
    assert!(
        stages.contains(&json!("bar")) && stages.contains(&json!("menu")),
        "the widths reach the stages {stages:?}, not bar and menu"
    );
}

/// badge returns the badge of the content card id in `core.grid`.
fn badge(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    cx.update(|_, cx| shell.read(cx).model().badge_value(id))
}

// contract: layout.group-owner.service
#[test]
fn the_service_of_the_plugin_of_the_owner_tab_acts_for_that_tab() {
    let mut app = TestAppContext::single();
    let mut served = model();
    for plugin in &mut served.plugins {
        plugin.service = Some("service.html".to_string());
    }
    let (_, shell, cx, record) = open_model(&mut app, served);
    let service = "service/main/plain";
    let tree = json!({"direction": "column", "children": [{"tabs": [{"tab": OTHER}]}, {"tabs": [{"plugin": TERM}]}]});
    let applied = run_as(
        &shell,
        cx,
        service,
        "core.layout.apply",
        json!({"group": {"name": "Room", "card": "b"}, "tree": tree, "owner": OWNER}),
    )
    .expect("the apply of the service");
    let room = applied["group"].as_str().expect("the group").to_string();
    let member = applied["cards"][0]["card"]
        .as_str()
        .expect("a member card")
        .to_string();
    let choices = json!(["탭으로", "펼치기"]);
    let offered = run_as(
        &shell,
        cx,
        service,
        "core.group.choices",
        json!({"group": room, "choices": choices, "choice": "탭으로"}),
    );
    let marked = run_as(
        &shell,
        cx,
        service,
        "core.card.badge",
        json!({"card": member, "text": "2/4"}),
    );
    assert_eq!((offered, marked), (Ok(Value::Null), Ok(Value::Null)));
    let held = stored(&shell, cx, &room);
    let shown = json!({"text": "2/4", "tone": "acc"});
    assert_eq!(held["choices"], choices);
    assert_eq!(badge(&shell, cx, &member), shown);
    // Every other surface stays refused: another tab of the plugin, the service of another plugin, and a service of another window.
    for caller in [OTHER, "service/main/term", "service/other/plain"] {
        assert_eq!(
            run_as(
                &shell,
                cx,
                caller,
                "core.group.choices",
                json!({"group": room, "choices": null})
            ),
            Err(format!(
                "group {room} belongs to {OWNER}; only its owner changes it"
            )),
            "{caller}"
        );
        assert_eq!(
            run_as(
                &shell,
                cx,
                caller,
                "core.card.badge",
                json!({"card": member, "text": null})
            ),
            Err(format!(
                "card {member} belongs to the group {room} of {OWNER}; only its owner changes it"
            )),
            "{caller}"
        );
    }
    assert_eq!(stored(&shell, cx, &room), held);
    assert_eq!(badge(&shell, cx, &member), shown);
    // The press of a person reaches the service that subscribed, as it reaches the owner tab.
    for surface in [service, OWNER, OTHER] {
        assert_eq!(subscribe(&shell, cx, &record, surface), Ok(()), "{surface}");
    }
    run(
        &shell,
        cx,
        "core.group.choice",
        json!({"group": room, "choice": "펼치기"}),
    )
    .expect("the choice of a person");
    let data = vec![json!({"group": room, "choice": "펼치기"})];
    assert_eq!(asked(&record, service), data);
    assert_eq!(asked(&record, OWNER), data);
    assert_eq!(asked(&record, OTHER), Vec::<Value>::new());
}
