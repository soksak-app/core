//! The modals of a window run as [presentations](../../../docs/spec/plugins.md#presentations) states them: `core.layout.open` with
//! the presentation `modal` adds a modal once, the modals wait in the order of their opens with the first shown, `core.modal.place`
//! turns a modal into a tab at its place or at a card and side, and `core.modal.close` ends a modal and answers again once it ended.

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

/// manifests are the plugins of the window: sign declares the presentation modal and takes the params url, and plain declares none.
fn manifests() -> Vec<Value> {
    vec![
        json!({"id": "sign", "name": "Sign", "mark": "S", "icon": r#"<path d="M2 2h12"/>"#, "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "presentations": ["tab", "modal"],
            "params": {"type": "object", "properties": {"url": {"type": "string"}}},
        }}),
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ]
}

/// model returns the model of the window main that shows the project p, whose active space s1 holds the cards a and b side by side,
/// a focused.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let mut model =
        Model::declared("main", &environment, &manifests()).expect("the declared model");
    let card = |id: &str, tab: &str| json!({"card": id, "data": {"activeId": tab, "tabs": [{"id": tab, "plugin": "plain", "title": tab}]}});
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
                    {"share": 0.5, "node": card("a", "tab-aaaaaa")},
                    {"share": 0.5, "node": card("b", "tab-bbbbbb")},
                ]}},
                "leader": "a", "lastCard": 2, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows the model and calls a host that answers every call with null, and draws a
/// frame.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx)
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

/// answer runs command with params as a request of the endpoint does, draws the next frame and returns the answer.
fn answer(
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

/// status reads the status name of the window.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
}

/// layout returns the stored layout of the space s1.
fn layout(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    cx.update(|_, cx| shell.read(cx).model().projects[0].record["spaces"][0]["layout"].clone())
}

/// tab_ids lists the tab ids and plugins of the stored card id.
fn tabs_of(layout: &Value, id: &str) -> Vec<(String, String)> {
    fn find<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
        if node["card"] == id {
            return Some(node);
        }
        node["kids"]
            .as_array()?
            .iter()
            .find_map(|kid| find(&kid["node"], id))
    }
    find(&layout["state"]["root"], id)
        .and_then(|node| node["data"]["tabs"].as_array())
        .into_iter()
        .flatten()
        .map(|tab| {
            (
                tab["id"].as_str().unwrap_or_default().to_string(),
                tab["plugin"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

#[gpui_kit::test]
fn a_modal_open_adds_one_modal_for_equal_params_and_the_modals_wait_in_order(
    app: &mut TestAppContext,
) {
    let (shell, cx) = open(app);
    let before = layout(&shell, cx);
    let open = json!({"card": "a", "plugin": "sign", "params": {"url": "https://a"}, "presentation": "modal"});
    let first = answer(&shell, cx, "core.layout.open", open.clone()).expect("the modal open");
    assert_eq!(
        first,
        json!({"card": null, "tab": "dialog/main/sign/@modal-1"})
    );
    assert_eq!(
        answer(&shell, cx, "core.layout.open", open).expect("the second open"),
        first,
        "a modal of equal params is the answer again"
    );
    let second = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "current", "side": "right", "neighbour": true, "plugin": "sign", "presentation": "modal"}),
    )
    .expect("the second modal");
    assert_eq!(second["tab"], "dialog/main/sign/@modal-2");
    assert_eq!(
        layout(&shell, cx),
        before,
        "an open of a modal changes no layout"
    );
    assert_eq!(
        status(&shell, cx, "core.modals"),
        json!([
            {"tab": "dialog/main/sign/@modal-1", "plugin": "sign", "params": {"url": "https://a"}, "title": null,
             "place": {"card": "a", "side": null, "neighbour": false}, "opener": "core", "shown": true},
            {"tab": "dialog/main/sign/@modal-2", "plugin": "sign", "params": null, "title": null,
             "place": {"card": "a", "side": "right", "neighbour": true}, "opener": "core", "shown": false},
        ])
    );
    assert_eq!(
        status(&shell, cx, "core.modal"),
        json!({"id": "dialog/main/sign/@modal-1", "mode": "dialog", "document": null, "plugin": "sign"})
    );
}

#[gpui_kit::test]
fn a_modal_open_refuses_a_plugin_without_the_presentation_a_path_and_wrong_params(
    app: &mut TestAppContext,
) {
    let (shell, cx) = open(app);
    let refusal = |cx: &mut VisualTestContext, params: Value| {
        answer(&shell, cx, "core.layout.open", params).expect_err("the refused open")
    };
    assert_eq!(
        refusal(
            cx,
            json!({"card": "a", "plugin": "plain", "presentation": "modal"})
        ),
        "plugin plain does not declare the presentation modal"
    );
    assert_eq!(
        refusal(
            cx,
            json!({"card": "a", "path": "/notes/a.md", "presentation": "modal"})
        ),
        "core.layout.open takes path only for a tab"
    );
    assert_eq!(
        refusal(
            cx,
            json!({"card": "a", "plugin": "sign", "params": {"url": 1}, "presentation": "modal"})
        ),
        "params do not match sign surface.params"
    );
    assert_eq!(
        refusal(
            cx,
            json!({"card": "zz", "plugin": "sign", "presentation": "modal"})
        ),
        "card zz is not in the layout of window main"
    );
    assert_eq!(status(&shell, cx, "core.modals"), json!([]));
    assert_eq!(status(&shell, cx, "core.modal"), Value::Null);
}

#[gpui_kit::test]
fn a_modal_place_turns_the_modal_into_a_tab_at_its_place_or_beside_a_card(
    app: &mut TestAppContext,
) {
    let (shell, cx) = open(app);
    let modal = |cx: &mut VisualTestContext, params: Value| {
        answer(&shell, cx, "core.layout.open", params).expect("the modal open")["tab"].clone()
    };
    let first = modal(
        cx,
        json!({"card": "b", "plugin": "sign", "params": {"url": "https://a"}, "presentation": "modal"}),
    );
    let placed = answer(&shell, cx, "core.modal.place", json!({"tab": first})).expect("the place");
    assert_eq!(placed["card"], "b");
    let tabs = tabs_of(&layout(&shell, cx), "b");
    assert_eq!(tabs.len(), 2, "the tab joins the card of the place");
    assert_eq!(
        (tabs[1].0.as_str(), tabs[1].1.as_str()),
        (placed["tab"].as_str().unwrap(), "sign")
    );
    assert_eq!(layout(&shell, cx)["focusedId"], "b");
    assert_eq!(
        status(&shell, cx, "core.modals"),
        json!([]),
        "the placed modal ended"
    );
    assert_eq!(
        answer(&shell, cx, "core.modal.place", json!({"tab": first})).expect_err("a second place"),
        format!("tab {} is no modal of window main", first.as_str().unwrap())
    );

    // A side of the card joins its neighbour toward the side when there is one.
    let second = modal(
        cx,
        json!({"card": "a", "plugin": "sign", "presentation": "modal"}),
    );
    let placed = answer(
        &shell,
        cx,
        "core.modal.place",
        json!({"tab": second, "card": "a", "side": "right"}),
    )
    .expect("the place beside a");
    assert_eq!(placed["card"], "b");
    assert_eq!(tabs_of(&layout(&shell, cx), "b").len(), 3);

    // A side without a neighbour splits the card.
    let third = modal(
        cx,
        json!({"card": "a", "plugin": "sign", "presentation": "modal"}),
    );
    let placed = answer(
        &shell,
        cx,
        "core.modal.place",
        json!({"tab": third, "card": "a", "side": "bottom"}),
    )
    .expect("the place below a");
    let card = placed["card"].as_str().expect("the new card").to_string();
    assert!(
        card != "a" && card != "b",
        "a split makes a new card, not {card}"
    );
    assert_eq!(
        tabs_of(&layout(&shell, cx), &card),
        vec![(
            placed["tab"].as_str().unwrap().to_string(),
            "sign".to_string()
        )]
    );
}

#[gpui_kit::test]
fn a_modal_close_ends_a_shown_or_waiting_modal_and_answers_again(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    let first = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "a", "plugin": "sign", "presentation": "modal"}),
    )
    .expect("the first modal")["tab"]
        .clone();
    let second = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "a", "plugin": "sign", "params": {"url": "https://b"}, "presentation": "modal"}),
    )
    .expect("the second modal")["tab"]
        .clone();
    let before = layout(&shell, cx);
    for _ in 0..2 {
        assert_eq!(
            answer(&shell, cx, "core.modal.close", json!({"tab": first})).expect("the close"),
            json!({"closed": true})
        );
    }
    assert_eq!(
        status(&shell, cx, "core.modals")[0]["tab"],
        second,
        "the waiting modal is shown"
    );
    assert_eq!(status(&shell, cx, "core.modals")[0]["shown"], true);
    assert_eq!(layout(&shell, cx), before, "a close changes no layout");
    assert_eq!(
        answer(
            &shell,
            cx,
            "core.modal.close",
            json!({"tab": "dialog/main/sign/@modal-9"})
        )
        .expect_err("no modal"),
        "tab dialog/main/sign/@modal-9 is no modal of window main"
    );
    assert_eq!(
        answer(&shell, cx, "core.modal.dismiss", json!({})),
        Ok(Value::Null)
    );
}

/// The tab files of a modal live as long as its tab state ([data files](../../../docs/spec/native-surfaces.md#data-files)):
/// `core.modal.place` moves them to the new tab, which starts with the tab state of the modal, and the end of a modal removes them.
#[gpui_kit::test]
fn a_modal_keeps_its_tab_files_as_long_as_its_tab_state(app: &mut TestAppContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let workspace: Arc<std::sync::Mutex<Vec<Value>>> = Arc::default();
    let recorded = workspace.clone();
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "workspace" => {
            let kind = argument["kind"].as_str().unwrap_or("");
            if kind == "tabFilesMove" || kind == "tabFilesRemove" {
                recorded
                    .lock()
                    .expect("the workspace calls")
                    .push(argument.clone());
            }
            Ok(if kind == "tabFiles" {
                json!([])
            } else {
                Value::Null
            })
        }
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    let first = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "b", "plugin": "sign", "params": {"url": "https://a"}, "presentation": "modal"}),
    )
    .expect("the modal open")["tab"]
        .clone();
    let placed = answer(&shell, cx, "core.modal.place", json!({"tab": first})).expect("the place");
    let calls = |workspace: &Arc<std::sync::Mutex<Vec<Value>>>| {
        workspace.lock().expect("the workspace calls").clone()
    };
    assert_eq!(
        calls(&workspace).first(),
        Some(&json!({"kind": "tabFilesMove", "tab": first, "to": placed["tab"]})),
        "the place moves the files of the modal to its new tab"
    );
    assert!(
        !calls(&workspace)
            .iter()
            .any(|call| call["kind"] == "tabFilesRemove" && call["tab"] == placed["tab"]),
        "the place removed the files of the new tab: {:?}",
        calls(&workspace)
    );
    let second = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "a", "plugin": "sign", "presentation": "modal"}),
    )
    .expect("the modal open")["tab"]
        .clone();
    answer(&shell, cx, "core.modal.close", json!({"tab": second})).expect("the close");
    assert!(
        calls(&workspace)
            .iter()
            .any(|call| call["kind"] == "tabFilesRemove" && call["tab"] == second),
        "the end of the modal {second} removed {:?}",
        calls(&workspace)
    );
}

/// settle runs the pending work of the window one step at a time and answers the steps that it took until no work is pending, or the
/// error that names the work that still ran after limit steps, so a loop of the window fails the test with a message instead of
/// holding it.
fn settle(shell: &Entity<Shell>, cx: &mut VisualTestContext, limit: usize) -> Result<usize, String> {
    for step in 0..limit {
        if !cx.executor().tick() {
            return Ok(step);
        }
    }
    let shown = cx.update(|_, cx| shell.read(cx).model().failures.len());
    Err(format!(
        "the window still runs work after {limit} steps and shows {shown} errors"
    ))
}

/// A host that refuses each placement leaves the window settled after a modal turns into a tab: each refusal shows once, as the
/// redraw of its occurrence ([notices](../../../docs/spec/notifications.md#notices)), so the toasts and the layout request that
/// they change place nothing again.
#[gpui_kit::test]
fn a_window_whose_placements_fail_settles_after_a_modal_place(app: &mut TestAppContext) {
    let (shell, cx) = open(app);
    let tab = answer(
        &shell,
        cx,
        "core.layout.open",
        json!({"card": "b", "plugin": "sign", "params": {"url": "https://a"}, "presentation": "modal"}),
    )
    .expect("the modal open")["tab"]
        .clone();
    let placed =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer("core.modal.place", &json!({"tab": tab}), cx)));
    placed.expect("the place");
    settle(&shell, cx, 2000).expect("the window settles");
    let shown: Vec<(String, String)> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| (failure.place.clone(), failure.text.clone()))
            .collect()
    });
    let mut once = shown.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), shown.len(), "an error shows more than once: {shown:?}");
}

/// open_placing opens a window of 1200 by 800 whose shell shows the model and calls a host that takes each placement and answers every
/// other call with null, and draws a frame.
fn open_placing(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx)
}

/// `core.surfaces` lists the shown modal, a dialog surface, with its plugin, `kind` `modal`, `sidebar` null and `dialog`
/// `{name: "@modal", opener}` of its start values, and the waiting modal not at all; the kind comes from the start values, not from
/// the form of the id ([dialogs](../../../docs/spec/plugins.md#dialogs), [presentations](../../../docs/spec/plugins.md#presentations)).
#[gpui_kit::test]
// contract: surfaces.dialog-row
fn the_surfaces_status_lists_the_shown_modal_with_the_kind_modal_and_its_dialog(
    app: &mut TestAppContext,
) {
    let (shell, cx) = open_placing(app);
    let open = |params: Value| json!({"card": "a", "plugin": "sign", "params": params, "presentation": "modal"});
    let shown = answer(
        &shell,
        cx,
        "core.layout.open",
        open(json!({"url": "https://a"})),
    )
    .expect("the modal open")["tab"]
        .clone();
    let waiting = answer(
        &shell,
        cx,
        "core.layout.open",
        open(json!({"url": "https://b"})),
    )
    .expect("the second modal")["tab"]
        .clone();
    redraw(cx);
    let listed = status(&shell, cx, "core.surfaces");
    let rows = listed.as_array().expect("the rows of core.surfaces");
    let row = rows
        .iter()
        .find(|row| row["surface"] == shown)
        .unwrap_or_else(|| panic!("core.surfaces does not list the shown modal {shown}: {listed}"));
    assert_eq!(
        json!({"surface": row["surface"], "plugin": row["plugin"], "kind": row["kind"], "sidebar": row["sidebar"],
            "dialog": row["dialog"], "visible": row["visible"], "placeholder": row["placeholder"]}),
        json!({"surface": shown, "plugin": "sign", "kind": "modal", "sidebar": null,
            "dialog": {"name": "@modal", "opener": "core"}, "visible": true, "placeholder": null}),
        "the row of the shown modal"
    );
    assert!(
        rows.iter().all(|row| row["surface"] != waiting),
        "core.surfaces lists the waiting modal: {listed}"
    );
}
