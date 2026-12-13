//! The shadow tree of a spec surface ([spec surface renderer](../../../docs/spec/spec-renderer.md)): resolving the spec against the
//! surface state, one apply per frame, the node cap and the load, the windowed lists, the local drafts, the elements of a surface, the
//! dispatcher and the inert tree after the service ends. The cases are those of the mygo test spec_surface_test.go. The messages are
//! applied by the reader of the protocol of the Rust sok under the caps of docs/spec/plugin-ui.json.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use gpui_kit::{IntoElement, div};
use serde_json::{Value, json};
use soksak_sok::ui_protocol::{DEFAULT_UI_CAPS, UiCaps};
use soksak_workbench_gpuikit::spec_surface::{
    SpecCall, SpecDispatcher, SpecDrawer, SpecDrawn, SpecElements, SpecPluginLoad, SpecProcessLoad,
    SpecReply, SpecRowsRequest, SpecScrolled, SpecSurface, SpecTimes, spec_load_of, spec_times_of,
};

const SPEC_ROOM: &str = r#"{"kind": "Column", "children": [
  {"kind": "statusText", "expose": "room.title", "props": {"color": "fg", "text": {"format": "{name} 보기", "values": {"name": "/name"}}}},
  {"kind": "statusText", "when": {"not": {"empty": "/notice"}}, "props": {"color": "fg", "text": "/notice"}},
  {"kind": "List", "id": "lines",
    "item": {"kind": "Switch", "on": "item:/speaker",
      "cases": {"owner": {"kind": "roomBubble", "props": {"owner": true, "text": "item:/text"}}},
      "default": {"kind": "roomBubble", "expose": "room.bubble", "props": {"who": "item:/speaker", "text": "item:/text"},
        "press": {"command": "room.open", "params": {"entry": "item:/id"}}}}},
  {"kind": "TextArea", "expose": "room.composer",
    "commit": {"command": "room.send", "valueName": "text", "on": ["enter"], "params": {"room": "/room"}}}
]}"#;

/// load_of is the load of surface, served by the process "service", read at its clock.
fn load_of(surface: &SpecSurface) -> Vec<SpecPluginLoad> {
    spec_load_of(&[surface], |_| "service".to_string(), surface.now())
}

fn room() -> SpecSurface {
    SpecSurface::new("clubhouse", "tab-1", SPEC_ROOM, DEFAULT_UI_CAPS).unwrap()
}

/// entry is a row {key, value} of the list lines.
fn entry(id: &str, speaker: &str, text: &str) -> Value {
    json!({"key": id, "value": {"id": id, "speaker": speaker, "text": text}})
}

/// room_state is the params of ui.state at revision with the first window of the list lines, length long.
fn room_state(revision: u64, notice: &str, length: usize, rows: Vec<Value>) -> Value {
    json!({"surface": "tab-1", "revision": revision, "state": {"name": "방", "room": "r1", "notice": notice},
        "lists": {"lines": {"length": length, "from": 0, "rows": rows}}})
}

/// offer offers params of call to surface and records its answer in answers.
fn offer(surface: &mut SpecSurface, call: &str, params: Value, answers: &Rc<RefCell<Vec<String>>>) {
    let answers = answers.clone();
    surface.offer(
        call,
        params,
        Box::new(move |answer: Result<SpecReply, String>| {
            answers.borrow_mut().push(match answer {
                Ok(reply) => reply.outcome,
                Err(text) => text,
            })
        }),
    );
}

fn find<'a>(tree: &'a [SpecDrawn], kind: &str) -> Option<&'a SpecDrawn> {
    tree.iter().find_map(|node| {
        if node.kind == kind {
            Some(node)
        } else {
            find(&node.children, kind)
        }
    })
}

#[test]
fn a_spec_surface_resolves_slots_when_switch_and_format() {
    let mut surface = room();
    let answers = Rc::default();
    let rows = vec![entry("a", "owner", "hi"), entry("b", "kim", "yo")];
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "", 2, rows),
        &answers,
    );
    assert!(surface.frame().applied);
    assert_eq!(*answers.borrow(), vec!["applied"]);
    let tree = surface.tree();
    let title = find(&tree, "statusText").unwrap();
    assert_eq!(
        (&title.props["text"], title.expose.as_str()),
        (&json!("방 보기"), "room.title")
    );
    assert_eq!(
        find(&tree, "Column").unwrap().children.len(),
        3,
        "when drops the empty notice"
    );
    let list = find(&tree, "List").unwrap();
    assert_eq!(
        (
            list.children.len(),
            &list.props["length"],
            &list.props["from"]
        ),
        (2, &json!(2), &json!(0))
    );
    let (owner, other) = (&list.children[0], &list.children[1]);
    assert_eq!(
        (
            owner.kind.as_str(),
            &owner.props["owner"],
            &owner.props["text"],
            owner.item.as_str()
        ),
        ("roomBubble", &json!(true), &json!("hi"), "a")
    );
    assert_eq!(
        (
            &other.props["who"],
            other.item.as_str(),
            &other.events["press"].params["entry"]
        ),
        (&json!("kim"), "b", &json!("b"))
    );
}

#[test]
fn a_spec_text_without_expose_draws_without_an_element_name() {
    use gpui_kit::{IntoElement, ParentElement, Styled, TestAppContext, VisualTestContext, Window, div, px};
    use soksak_workbench_gpuikit::{
        binder::Binder,
        components::{FrameLook, Palette, read_font_families},
        components_binder::Root,
        components_spec::{SpecDispatcher, SpecPress},
        components_spec_kinds::generated_spec_kinds,
        spec_surface::{SpecDrawn, SpecSurface},
    };
    use std::rc::Rc;

    struct Page {
        binder: Rc<Binder>,
        surface: SpecSurface,
        dispatcher: SpecDispatcher,
    }
    impl gpui_kit::Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            let tree = self.surface.tree();
            let elements = self.dispatcher.draw("tab-room", &tree, window, cx);
            Root::new(self.binder.clone()).child(div().w(px(100.)).children(elements))
        }
    }
    let mut app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let binder = Rc::new(Binder::default());
    let surface = SpecSurface::new("probe", "tab-room", r#"{"kind":"Column","children":[{"kind":"Text","props":{"text":"room"}}]}"#, soksak_sok::ui_protocol::DEFAULT_UI_CAPS).expect("spec fixture");
    let look = FrameLook { palette: Palette::declared("midnight", "dark").unwrap(), size: 13., frame: 1. };
    let dispatcher = SpecDispatcher::new("gpuikit", Rc::new(|_| {}), vec![generated_spec_kinds(binder.clone(), look, SpecPress::new(|_, _, _, _, _, _| {}))]);
    let page_binder = binder.clone();
    let (_, cx): (_, &mut VisualTestContext) = app.add_window_view(move |_, _| Page { binder: page_binder, surface, dispatcher });
    for _ in 0..3 {
        cx.run_until_parked();
        cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx) });
    }
    assert!(soksak_workbench_gpuikit::components::take_draw_errors().is_empty(), "an empty expose must not be reported as undeclared");
}

#[test]
fn a_spec_surface_applies_once_per_frame_in_arrival_order() {
    let mut surface = room();
    let answers = Rc::default();
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "one", 0, vec![]),
        &answers,
    );
    offer(
        &mut surface,
        "ui.state",
        room_state(3, "three", 0, vec![]),
        &answers,
    );
    offer(
        &mut surface,
        "ui.state",
        room_state(2, "two", 0, vec![]),
        &answers,
    );
    assert!(answers.borrow().is_empty(), "answered before the frame");
    assert!(surface.frame().applied);
    assert_eq!(*answers.borrow(), vec!["applied", "applied", "unchanged"]);
    let tree = surface.tree();
    assert_eq!(
        find(&tree, "Column").unwrap().children[1].props["text"],
        json!("three")
    );
    assert_eq!((surface.revision(), surface.builds()), (3, 1));
    let load = load_of(&surface);
    assert_eq!(
        (
            load.len(),
            load[0].plugin.as_str(),
            load[0].surfaces,
            load[0].updates_per_second,
            load[0].applied_per_second
        ),
        (1, "clubhouse", 1, 3, 2)
    );
    assert!(!surface.frame().applied, "an idle frame applied");
    assert_eq!(surface.builds(), 1);
}

#[test]
fn a_spec_surface_counts_refusals_and_keeps_the_last_tree() {
    // The state of notice "kept" counts 42 bytes and that of "too-big" 45 (plugin-ui.md "Caps"); the cap 44 refuses the second.
    let caps = UiCaps {
        state_bytes: 44,
        ..DEFAULT_UI_CAPS
    };
    let mut surface = SpecSurface::new("clubhouse", "tab-1", SPEC_ROOM, caps).unwrap();
    let answers = Rc::default();
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "kept", 0, vec![]),
        &answers,
    );
    surface.frame();
    offer(
        &mut surface,
        "ui.state",
        room_state(2, "too-big", 0, vec![]),
        &answers,
    );
    let frame = surface.frame();
    assert!(!frame.applied);
    assert_eq!(
        frame.refused,
        vec!["ui tab-1: state of 45 bytes exceeds 44"]
    );
    assert_eq!(
        find(&surface.tree(), "Column").unwrap().children[1].props["text"],
        json!("kept")
    );
    assert_eq!(
        load_of(&surface)[0].refused,
        BTreeMap::from([("stateBytes".to_string(), 1)])
    );
}

#[test]
fn a_spec_surface_refuses_more_nodes_than_the_cap() {
    let item = json!({"kind": "Row", "children": vec![json!({"kind": "statusText", "props": {"color": "fg"}}); 10]});
    let spec = json!({"kind": "List", "id": "l", "item": item}).to_string();
    let mut surface = SpecSurface::new("p", "s", &spec, DEFAULT_UI_CAPS).unwrap();
    let rows: Vec<Value> = (0..DEFAULT_UI_CAPS.window_rows)
        .map(|i| json!({"key": i.to_string(), "value": {}}))
        .collect();
    let answers = Rc::default();
    let params = json!({"surface": "s", "revision": 1, "state": {},
        "lists": {"l": {"length": rows.len(), "from": 0, "rows": rows}}});
    offer(&mut surface, "ui.state", params, &answers);
    let frame = surface.frame();
    let want = "ui s: 5633 nodes exceed the cap 5000";
    assert!(!frame.applied);
    assert_eq!(
        (frame.refused, answers.borrow().clone(), surface.revision()),
        (vec![want.to_string()], vec![want.to_string()], 0)
    );
    assert_eq!(load_of(&surface)[0].refused.get("nodes"), Some(&1));
}

#[test]
fn a_spec_surface_undoes_every_message_of_a_frame_over_the_node_cap() {
    let item = json!({"kind": "Row", "children": vec![json!({"kind": "statusText", "props": {"color": "fg"}}); 10]});
    let spec = json!({"kind": "List", "id": "l", "item": item}).to_string();
    let mut surface = SpecSurface::new("p", "s", &spec, DEFAULT_UI_CAPS).unwrap();
    let rows = |from: usize, count: usize| -> Vec<Value> {
        (from..from + count)
            .map(|i| json!({"key": format!("k{i}"), "value": {}}))
            .collect()
    };
    let answers = Rc::default();
    let first = json!({"surface": "s", "revision": 1, "state": {"notice": "a"},
        "lists": {"l": {"length": 10, "from": 0, "rows": rows(0, 10)}}});
    offer(&mut surface, "ui.state", first, &answers);
    surface.frame();
    let bytes = load_of(&surface)[0].state_bytes;
    let notice = json!({"surface": "s", "base": 1, "revision": 2,
        "ops": [{"op": "replace", "path": "/notice", "value": "b"}]});
    let grow = json!({"surface": "s", "base": 2, "revision": 3,
        "ops": [{"op": "rows.insert", "list": "l", "at": 10, "rows": rows(10, 500)}]});
    offer(&mut surface, "ui.patch", notice, &answers);
    offer(&mut surface, "ui.patch", grow, &answers);
    let frame = surface.frame();
    let want = "ui s: 5611 nodes exceed the cap 5000".to_string();
    assert!(!frame.applied);
    assert_eq!(
        answers.borrow().clone(),
        vec!["applied".to_string(), want.clone(), want]
    );
    assert_eq!(surface.revision(), 1);
    let after = load_of(&surface)[0].state_bytes;
    assert!(
        bytes > 0 && after == bytes,
        "state bytes {after}, {bytes} before"
    );
    let list = find(&surface.tree(), "List").unwrap().clone();
    assert_eq!(
        (list.children.len(), &list.props["length"]),
        (10, &json!(10))
    );
}

#[test]
fn a_spec_surface_windows_a_list_and_asks_for_the_window() {
    let mut surface = room();
    let answers = Rc::default();
    let rows = vec![entry("0", "kim", "r0"), entry("1", "kim", "r1")];
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "", 100, rows),
        &answers,
    );
    surface.frame();
    surface.view("lines", 40, 10);
    let frame = surface.frame();
    let want = SpecRowsRequest {
        surface: "tab-1".into(),
        list: "lines".into(),
        from: 30,
        count: 30,
        revision: 1,
    };
    assert_eq!(frame.rows, vec![want]);
    let tree = surface.tree();
    let list = find(&tree, "List").unwrap();
    assert_eq!(
        (
            list.children.len(),
            list.children[0].empty,
            &list.props["from"],
            &list.props["length"]
        ),
        (30, true, &json!(30), &json!(100))
    );
    assert!(
        surface.frame().rows.is_empty(),
        "asked again while in flight"
    );
    let rows: Vec<Value> = (0..30u8)
        .map(|i| (b'A' + i) as char)
        .map(|id| entry(&id.to_string(), "kim", &format!("r{id}")))
        .collect();
    let moved = json!({"surface": "tab-1", "list": "lines", "revision": 1, "from": 31, "rows": []});
    offer(&mut surface, "ui.rows.reply", moved, &answers);
    surface.frame();
    assert_eq!(
        answers.borrow().last().map(String::as_str),
        Some("stale"),
        "a reply of another range"
    );
    let reply =
        json!({"surface": "tab-1", "list": "lines", "revision": 1, "from": 30, "rows": rows});
    offer(&mut surface, "ui.rows.reply", reply, &answers);
    surface.frame();
    let tree = surface.tree();
    let row = &find(&tree, "List").unwrap().children[5];
    assert_eq!(
        (row.empty, row.item.as_str(), &row.props["text"]),
        (false, "F", &json!("rF"))
    );
    surface.view("lines", 300, 10);
    let asked = surface.frame().rows;
    assert_eq!(
        asked
            .iter()
            .map(|ask| (ask.from, ask.count))
            .collect::<Vec<_>>(),
        vec![(80, 20)]
    );
}

#[test]
fn a_spec_surface_keeps_drafts_and_commits_on_enter_outside_composition() {
    let mut surface = room();
    let answers = Rc::default();
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "", 0, vec![]),
        &answers,
    );
    surface.frame();
    surface.set_draft("room.composer", "", "안녕");
    offer(
        &mut surface,
        "ui.state",
        room_state(2, "", 0, vec![]),
        &answers,
    );
    surface.frame();
    assert_eq!(find(&surface.tree(), "TextArea").unwrap().draft, "안녕");
    assert_eq!(
        surface.commit("room.composer", "", "enter", true),
        None,
        "an Enter during a composition committed"
    );
    assert_eq!(
        surface.commit("room.composer", "", "blur", false),
        None,
        "a blur committed although on holds only enter"
    );
    let params = json!({"room": "r1", "text": "안녕"})
        .as_object()
        .unwrap()
        .clone();
    let want = SpecCall {
        command: "room.send".into(),
        params,
        revision: 2,
    };
    assert_eq!(
        surface.commit("room.composer", "", "enter", false),
        Some(want)
    );
    assert_eq!(
        surface.draft("room.composer", ""),
        "안녕",
        "only core.ui.field.set sets the draft"
    );
}

#[test]
fn a_spec_surface_emits_the_ui_events() {
    let mut surface = room();
    let answers = Rc::default();
    for revision in [1, 2, 2] {
        let state = room_state(revision, "", 1, vec![entry("a", "kim", "hi")]);
        offer(&mut surface, "ui.state", state, &answers);
    }
    surface.frame();
    surface.presented();
    surface.presented();
    surface.service_ended();
    surface.press("room.bubble", "a", "press", None);
    surface.commit("room.composer", "", "enter", false);
    let events: Vec<(&str, &str, Value)> = surface
        .take_events()
        .into_iter()
        .map(|event| (event.level, event.event, event.fields))
        .collect();
    assert_eq!(
        events,
        vec![
            (
                "debug",
                "workbench.ui.applied",
                json!({"surface": "tab-1", "revision": 1})
            ),
            (
                "debug",
                "workbench.ui.applied",
                json!({"surface": "tab-1", "revision": 2})
            ),
            (
                "debug",
                "workbench.ui.presented",
                json!({"surface": "tab-1", "revision": 2})
            ),
            (
                "info",
                "workbench.ui.inert",
                json!({"surface": "tab-1", "plugin": "clubhouse"})
            ),
            (
                "info",
                "workbench.ui.inert",
                json!({"surface": "tab-1", "plugin": "clubhouse"})
            ),
        ]
    );
    assert!(surface.take_events().is_empty());
}

#[test]
fn a_spec_surface_commits_the_value_on_enter_and_blur_by_default() {
    let spec = r#"{"kind": "TextArea", "expose": "note.body", "commit": {"command": "note.save", "params": {"room": "/room"}}}"#;
    let mut surface = SpecSurface::new("notes", "tab-1", spec, DEFAULT_UI_CAPS).unwrap();
    let answers = Rc::default();
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "", 0, vec![]),
        &answers,
    );
    surface.frame();
    surface.set_draft("note.body", "", "메모");
    let params = json!({"room": "r1", "value": "메모"})
        .as_object()
        .unwrap()
        .clone();
    let want = SpecCall {
        command: "note.save".into(),
        params,
        revision: 1,
    };
    for trigger in ["blur", "enter"] {
        assert_eq!(
            surface.commit("note.body", "", trigger, false),
            Some(want.clone()),
            "commit on {trigger}"
        );
    }
}

#[test]
fn a_spec_surface_is_inert_after_the_service_ends() {
    let mut surface = room();
    let answers = Rc::default();
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "", 1, vec![entry("a", "kim", "hi")]),
        &answers,
    );
    surface.frame();
    let (place, text) = surface.service_ended();
    assert_eq!(
        (place.as_str(), text.as_str()),
        (
            "ui clubhouse",
            "the service of clubhouse ended; its screens wait for it to start again"
        )
    );
    let tree = surface.tree();
    assert!(tree.len() == 1 && tree[0].inert && find(&tree, "roomBubble").unwrap().inert);
    assert_eq!(surface.press("room.bubble", "a", "press", None), None);
    surface.set_draft("room.composer", "", "x");
    assert_eq!(surface.commit("room.composer", "", "enter", false), None);
    offer(
        &mut surface,
        "ui.state",
        room_state(2, "", 1, vec![entry("a", "kim", "hi")]),
        &answers,
    );
    surface.frame();
    assert!(!surface.inert());
    let call = surface.press("room.bubble", "a", "press", None).unwrap();
    assert_eq!((call.command.as_str(), call.revision), ("room.open", 2));
}

#[test]
fn spec_elements_include_select_and_choice_parts() {
    let surface = SpecSurface::new(
        "probe",
        "tab-1",
        r#"{"kind":"Column","children":[{"kind":"Select","expose":"probe.select","props":{"options":[]}},{"kind":"ChoiceGroup","expose":"probe.group","props":{"options":[]}}]}"#,
        DEFAULT_UI_CAPS,
    )
    .unwrap();
    assert_eq!(
        surface.elements(),
        vec![
            "probe.group",
            "probe.group.choice",
            "probe.select",
            "probe.select.current",
            "probe.select.option",
        ]
    );
}

#[test]
fn spec_elements_are_registered_per_surface() {
    let surface = room();
    assert_eq!(
        surface.elements(),
        vec!["room.bubble", "room.composer", "room.title"]
    );
    let mut elements = SpecElements::default();
    elements.register("tab-1", surface.elements());
    elements.register("tab-2", vec!["room.title".to_string()]);
    assert!(elements.declares("room.composer") && !elements.declares("room.other"));
    let groups = elements.groups();
    assert_eq!(groups.keys().collect::<Vec<_>>(), vec!["tab-1", "tab-2"]);
    assert_eq!(groups["tab-2"], vec!["room.title"]);
    elements.unregister("tab-1");
    assert!(!elements.declares("room.composer") && elements.declares("room.title"));
}

#[test]
fn the_spec_dispatcher_draws_registered_kinds_and_records_gaps() {
    let reported = Rc::new(RefCell::new(Vec::<String>::new()));
    let drawer = SpecDrawer::new(|_, _, _, _| div().into_any_element());
    let generated = BTreeMap::from([("statusText".to_string(), drawer.clone())]);
    let plan = BTreeMap::from([("roomBubble".to_string(), drawer)]);
    let sink = reported.clone();
    let report = Rc::new(move |text: String| sink.borrow_mut().push(text));
    let dispatcher = SpecDispatcher::new("gpuikit", report, vec![generated, plan]);
    assert!(dispatcher.drawer_of("tab-1", "statusText").is_some());
    assert!(dispatcher.drawer_of("tab-1", "roomBubble").is_some());
    assert!(dispatcher.drawer_of("tab-1", "TextArea").is_none());
    assert!(dispatcher.drawer_of("tab-1", "TextArea").is_none());
    assert_eq!(
        *reported.borrow(),
        vec!["ui tab-1: kind TextArea has no component in gpuikit"]
    );
    assert_eq!(dispatcher.gaps(), vec!["TextArea"]);
}

/// SPEC_SHAPES reads the node shapes of the protocol (docs/spec/plugin-ui.md#surface-spec): format with its values and escaped braces,
/// the text of a number and a boolean, eq of two JSON values, in of an array read from the state, and a Switch on a boolean and a number.
const SPEC_SHAPES: &str = r#"{"kind": "Column", "children": [
  {"kind": "statusText", "expose": "a", "props": {"color": "fg", "text": {"format": "{{{n}}} {on}{none}", "values": {"n": "/n", "on": "/on", "none": "/missing"}}}},
  {"kind": "statusText", "expose": "b", "when": {"eq": ["/pair", {"x": 1, "y": [2]}]}, "props": {"color": "fg"}},
  {"kind": "statusText", "expose": "c", "when": {"in": ["/pick", "/picks"]}, "props": {"color": "fg"}},
  {"kind": "Switch", "on": "/on", "cases": {"true": {"kind": "statusText", "expose": "d", "props": {"color": "fg"}}}},
  {"kind": "Switch", "on": "/n", "cases": {"1.5": {"kind": "statusText", "expose": "e", "props": {"color": "fg"}}}},
  {"kind": "statusText", "expose": "f", "props": {"color": "fg", "text": {"format": "{v}", "values": {"v": "/v"}}}}
]}"#;

fn shapes_state(revision: u64, v: Value) -> Value {
    json!({"surface": "tab-1", "revision": revision, "lists": {},
        "state": {"n": 1.5, "on": true, "pair": {"y": [2.0], "x": 1}, "pick": "b", "picks": ["a", "b"], "v": v}})
}

#[test]
fn a_spec_surface_reads_the_node_shapes_of_the_protocol() {
    for (spec, want) in [
        (
            r#"{"kind": "Column", "children": [{"kind": "statusText", "events": {}, "props": {"color": "fg"}}]}"#,
            "ui tab-1: node at /children/0 has no member events",
        ),
        (
            r#"{"kind": "Column", "children": [{"kind": "statusText", "when": {"eq": ["/a", 1], "ne": ["/a", 2]}, "props": {"color": "fg"}}]}"#,
            "ui tab-1: when at /children/0 must be one of eq, ne, in, empty, not",
        ),
        (
            r#"{"kind": "Column", "children": [{"kind": "statusText", "when": {"gt": ["/a", 1]}, "props": {"color": "fg"}}]}"#,
            "ui tab-1: when at /children/0 must be one of eq, ne, in, empty, not",
        ),
        (
            r#"{"kind": "statusText", "props": {"color": "fg", "text": {"format": "{who}", "values": {}}}}"#,
            "ui tab-1: format at /props/text names no value who",
        ),
        (
            r#"{"kind": "statusText", "props": {"color": "fg", "text": {"format": "{who", "values": {"who": "/a"}}}}"#,
            "ui tab-1: format at /props/text has an unclosed brace",
        ),
    ] {
        let error = SpecSurface::new("p", "tab-1", spec, DEFAULT_UI_CAPS).err();
        assert_eq!(error.as_deref(), Some(want), "spec {spec}");
    }
    let mut surface = SpecSurface::new("p", "tab-1", SPEC_SHAPES, DEFAULT_UI_CAPS).unwrap();
    let answers = Rc::default();
    offer(
        &mut surface,
        "ui.state",
        shapes_state(1, json!("ok")),
        &answers,
    );
    surface.frame();
    let tree = surface.tree();
    let drawn: BTreeMap<&str, &SpecDrawn> = tree[0]
        .children
        .iter()
        .map(|node| (node.expose.as_str(), node))
        .collect();
    assert_eq!(
        drawn["a"].props["text"],
        json!("{1.5} true"),
        "escaped braces, the JSON text of a number and a boolean, null as no text"
    );
    for expose in ["b", "c", "d", "e"] {
        assert!(drawn.contains_key(expose), "node {expose} is not drawn");
    }
    offer(
        &mut surface,
        "ui.state",
        shapes_state(2, json!([1])),
        &answers,
    );
    surface.frame();
    assert_eq!(
        surface.tree()[0].children[5].props["text"],
        json!("ok"),
        "a format of an array keeps the last text"
    );
    assert_eq!(
        surface.problems(),
        vec!["ui tab-1: format at /children/5/props/text value v is not a text, number, boolean or null".to_string()]
    );
}

/// A prop whose component param has no default is required, and a color prop names a theme token: the mount refuses a node that
/// misses a required prop or names an unknown token with its JSON pointer, and a token read from the state that is unknown refuses the
/// apply, with no color in its place.
#[test]
fn a_spec_surface_refuses_a_missing_prop_and_an_unknown_color_token() {
    for (spec, want) in [
        (
            r#"{"kind": "Column", "children": [{"kind": "statusText", "props": {"text": "x"}}]}"#,
            "ui tab-1: node statusText at /children/0 misses the prop color",
        ),
        (
            r#"{"kind": "Column", "children": [{"kind": "statusBar", "expose": "b"}]}"#,
            "ui tab-1: node statusBar at /children/0 misses the prop size",
        ),
        (
            r#"{"kind": "statusText", "props": {"color": "purple"}}"#,
            "ui tab-1: color purple at /props/color is no theme token",
        ),
        (
            r#"{"kind": "statusButton", "props": {"label": "go", "color": "purple"}}"#,
            "ui tab-1: color purple at /props/color is no theme token",
        ),
    ] {
        let error = SpecSurface::new("p", "tab-1", spec, DEFAULT_UI_CAPS).err();
        assert_eq!(error.as_deref(), Some(want), "spec {spec}");
    }
    let spec = r#"{"kind": "statusText", "expose": "t", "props": {"color": "/tone"}}"#;
    let mut surface = SpecSurface::new("p", "tab-1", spec, DEFAULT_UI_CAPS).unwrap();
    let state = |revision: u64, tone: &str| json!({"surface": "tab-1", "revision": revision, "state": {"tone": tone}, "lists": {}});
    let answers: Rc<RefCell<Vec<String>>> = Rc::default();
    offer(&mut surface, "ui.state", state(1, "purple"), &answers);
    let frame = surface.frame();
    let want = "ui tab-1: color purple at /props/color is no theme token".to_string();
    assert!(!frame.applied);
    assert_eq!(
        (frame.refused, answers.borrow().clone(), surface.revision()),
        (vec![want.clone()], vec![want], 0)
    );
    assert_eq!(load_of(&surface)[0].refused.get("shape"), Some(&1));
    answers.borrow_mut().clear();
    offer(&mut surface, "ui.state", state(1, "fg2"), &answers);
    assert!(surface.frame().applied);
    assert_eq!(answers.borrow().clone(), vec!["applied".to_string()]);
    assert_eq!(surface.tree()[0].props.get("color"), Some(&json!("fg2")));
}

/// The surface reports the visible rows of a drawn list once per change as ui.scrolled, with the length and whether the last row is
/// visible, and keeps a ui.scroll of the service for the drawer of the list
/// ([plugin UI](../../../docs/spec/plugin-ui.md#messages)).
#[test]
fn a_spec_surface_reports_the_scroll_of_a_list() {
    let mut surface = room();
    let answers = Rc::default();
    let row = || vec![entry("0", "kim", "r0")];
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "", 100, row()),
        &answers,
    );
    surface.frame();
    let scrolled = |first, length, at_end| SpecScrolled {
        surface: "tab-1".into(),
        list: "lines".into(),
        first,
        visible: 10,
        length,
        at_end,
    };
    surface.view("lines", 40, 10);
    assert_eq!(surface.frame().scrolled, vec![scrolled(40, 100, false)]);
    assert_eq!(surface.frame().scrolled, vec![]);
    surface.view("lines", 90, 10);
    assert_eq!(surface.frame().scrolled, vec![scrolled(90, 100, true)]);
    offer(
        &mut surface,
        "ui.state",
        room_state(2, "", 120, row()),
        &answers,
    );
    assert_eq!(surface.frame().scrolled, vec![scrolled(90, 120, false)]);
    assert_eq!(surface.scroll("lines", "end"), Ok(()));
    assert_eq!(surface.scroll_request("lines").as_deref(), Some("end"));
    assert_eq!(surface.scroll_request("lines"), None);
    assert_eq!(
        surface.scroll("lines", "middle"),
        Err(
            "view call ui.scroll params must be {surface, list, to} with to start or end"
                .to_string()
        )
    );
    assert_eq!(
        surface.scroll("other", "end"),
        Err("ui tab-1: list other is not drawn".to_string())
    );
    surface.unview("lines");
    surface.view("lines", 90, 10);
    assert_eq!(surface.frame().scrolled.len(), 1);
}

// core.ui.field.set sets the draft of a drawn text field only, and commits nothing
// ([local input](../../../docs/spec/spec-renderer.md#local-input)).
#[test]
fn a_spec_surface_sets_the_draft_of_a_drawn_text_field_only() {
    let spec = r#"{"kind": "Column", "children": [
  {"kind": "TextArea", "expose": "note.body", "commit": {"command": "note.save", "params": {"room": "/room"}}},
  {"kind": "statusText", "expose": "note.title", "props": {"color": "fg", "text": "/room"}}]}"#;
    let mut surface = SpecSurface::new("notes", "tab-1", spec, DEFAULT_UI_CAPS).unwrap();
    let answers = Rc::default();
    offer(
        &mut surface,
        "ui.state",
        room_state(1, "", 0, vec![]),
        &answers,
    );
    surface.frame();
    surface.set_field("note.body", "", "메모").unwrap();
    assert_eq!(surface.draft("note.body", ""), "메모");
    for (name, item, want) in [
        (
            "note.title",
            "",
            "ui tab-1: note.title is no drawn text field",
        ),
        (
            "note.body",
            "r9",
            "ui tab-1: note.body of row r9 is no drawn text field",
        ),
        (
            "note.none",
            "",
            "ui tab-1: note.none is no drawn text field",
        ),
    ] {
        assert_eq!(surface.set_field(name, item, "x").unwrap_err(), want);
    }
}

/// The load of a plugin counts the messages received and applied in the last second per plugin and per service process, keeps the
/// refusals since start, and measures the applies and the layouts over the last 256 (docs/spec/plugin-ui.md#load).
#[test]
fn the_load_counts_per_second_per_process_and_times_the_last_256() {
    let now = Rc::new(RefCell::new(1000.0));
    let clock = {
        let now = now.clone();
        Rc::new(move || *now.borrow())
    };
    let mut one = room();
    let mut two = SpecSurface::new("clubhouse", "tab-2", SPEC_ROOM, DEFAULT_UI_CAPS).unwrap();
    one.set_clock(clock.clone());
    two.set_clock(clock);
    let answers = Rc::new(RefCell::new(Vec::new()));
    offer(
        &mut one,
        "ui.state",
        room_state(1, "one", 0, vec![]),
        &answers,
    );
    offer(
        &mut one,
        "ui.state",
        room_state(1, "again", 0, vec![]),
        &answers,
    );
    one.frame();
    *now.borrow_mut() = 1500.0;
    offer(
        &mut two,
        "ui.state",
        room_state(1, "two", 0, vec![]),
        &answers,
    );
    two.frame();
    let process = |surface: &SpecSurface| match surface.surface() {
        "tab-1" => "svc-a".to_string(),
        _ => "svc-b".to_string(),
    };
    let load = spec_load_of(&[&two, &one], process, 1500.0);
    assert_eq!(load.len(), 1);
    assert_eq!(
        (
            load[0].surfaces,
            load[0].updates_per_second,
            load[0].applied_per_second
        ),
        (2, 3, 2)
    );
    assert_eq!(
        load[0].processes,
        vec![
            SpecProcessLoad {
                surfaces: vec!["tab-1".to_string()],
                updates_per_second: 2,
                applied_per_second: 1
            },
            SpecProcessLoad {
                surfaces: vec!["tab-2".to_string()],
                updates_per_second: 1,
                applied_per_second: 1
            },
        ]
    );
    let later = &spec_load_of(&[&one, &two], process, 2200.0)[0];
    assert_eq!(
        (
            later.updates_per_second,
            later.applied_per_second,
            later.processes[0].updates_per_second
        ),
        (1, 1, 0),
        "only the messages of the last second"
    );
    let fields = serde_json::to_value(later).unwrap();
    for name in [
        "plugin",
        "processes",
        "surfaces",
        "updatesPerSecond",
        "appliedPerSecond",
        "refused",
        "nodes",
        "stateBytes",
        "applyMs",
        "layoutMs",
    ] {
        assert!(fields.get(name).is_some(), "{fields} has no {name}");
    }
    let samples: Vec<f64> = (1..=300).map(f64::from).collect();
    // The last 256 of 300 samples are 45..300: p50 is the 128th (172), p95 the 244th (288), max 300.
    assert_eq!(
        spec_times_of(&samples),
        SpecTimes {
            p50: 172.0,
            p95: 288.0,
            max: 300.0
        }
    );
    assert_eq!(spec_times_of(&[]), SpecTimes::default());
}
