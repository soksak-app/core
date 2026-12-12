//! The hold of the timers of a shown notice by the pointer and the keyboard focus on its drawn toast or status line: each case of
//! `docs/spec/cases/notice-holds.json`, which the page and the mygo workbench run through their drawn windows as well
//! ([places](../../../docs/spec/notifications.md#places)). The window draws the card a with a tab of the plugin acme beside the focused
//! card b; its clock is the clock of the test, and the executor of the test runs the timer of the window when the clock passes.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

use gpui_kit::{
    Entity, Role, TestAppContext, VisualTestContext, base::test_support, point, px, size,
};
use jiff::{SignedDuration, ZonedDateTime};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    notices::{Clock, counted_title},
    shell::{Model, Project, Shell},
};

/// NOW is the time of the window at the start of each case.
const NOW: &str = "2026-12-06T10:00:00+09:00[+09:00]";

thread_local! {
    /// PASSED is the milliseconds that the steps advance of the running case let pass since [NOW]. Each test runs on its own thread
    /// and its own clock, so the tests of this file that run in parallel do not share the time of one another.
    static PASSED: Cell<i64> = const { Cell::new(0) };
}

/// now returns [NOW] and the time that the steps advance let pass.
fn now() -> ZonedDateTime {
    let start: ZonedDateTime = NOW.parse().expect("the time of the tests");
    start
        .checked_add(SignedDuration::from_millis(PASSED.get()))
        .expect("the time of the case")
}

/// model returns the model of a window at [now] that loaded the plugin acme and shows the project p, whose space holds the card a
/// with the active tab t1 of acme titled build and the focused card b.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let manifests = [
        json!({"id": "acme", "name": "Acme", "mark": "A", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.clock = Clock(now);
    let card = |card: &str, tab: &str, title: &str| {
        json!({"card": card, "data": {"activeId": tab, "tabs": [
            {"id": tab, "plugin": "acme", "title": title, "origin": {"directory": null}},
        ]}})
    };
    let state = json!({"root": {"cut": "x", "kids": [
        {"share": 0.5, "node": card("a", "t1", "build")},
        {"share": 0.5, "node": card("b", "t2", "logs")},
    ]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({"activeSpaceId": "s1", "named": 2, "spaces": [
            {"id": "s1", "title": "space 1", "layout": {"state": state, "leader": "a", "lastCard": 2, "focusedId": "b"}},
        ]}),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of model whose host answers the calls of a window without stored notices, and draws a frame.
fn open(
    app: &mut TestAppContext,
    model: Model,
) -> (Entity<Shell>, Rc<Binder>, &mut VisualTestContext) {
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                // The tab state store and the folders of the tab files that the window reads when it opens are empty.
                "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
                "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
                "workspace" if argument["kind"] == "notices" => Ok(Value::Null),
                "workspace" if argument["kind"] == "noticesPut" => Ok(json!(1)),
                "compositionDeclare" | "presentSurfaces" | "surfaceFocus" | "log" | "setTheme" => {
                    Ok(Value::Null)
                }
                "pluginsState" | "sidecarsOutdated" => {
                    plugin_state::answer(name).ok_or_else(|| format!("no answer of {name}"))
                }
                "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
                _ => Err(format!("the tests call no host call {name} {argument}")),
            });
            let mut shell = Shell::new(binder, model, calls, window, cx);
            shell.read_notices(cx);
            shell
        }
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, binder, cx)
}

/// redraw runs the pending work of the window, the deferred holds included, and draws the next frame.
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

/// place returns the middle of the drawn place of the notice id: its toast, the toast whose close control closes id, or its status
/// line, the line of the card a; None when the place is not drawn.
fn place(binder: &Binder, id: &str, place: &str) -> Option<gpui_kit::Point<gpui_kit::Pixels>> {
    let tree = binder.tree();
    let element = match place {
        "toast" => tree.iter().find(|element| {
            element.name == "core.notices.close"
                && element
                    .press
                    .as_ref()
                    .and_then(|press| binder.pressed_command(press))
                    .is_some_and(|(_, params)| params["id"] == id)
        }),
        _ => tree
            .iter()
            .find(|element| element.name == "core.card.notice"),
    }?;
    let center = element.bounds?.center();
    Some(point(
        px(f32::from(center.x).round()),
        px(f32::from(center.y).round()),
    ))
}

#[gpui_kit::test]
fn each_notice_hold_case_holds_its_timers(app: &mut TestAppContext) {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/notice-holds.json"
    );
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("read notice-holds.json"))
            .expect("notice-holds.json is JSON");
    app.update(gpui_kit::init);
    for each in file["cases"].as_array().expect("cases") {
        PASSED.set(0);
        let (shell, binder, cx) = open(app, model());
        let mut ids: Vec<String> = Vec::new();
        for step in each["steps"].as_array().expect("steps") {
            let at = || ids[step["at"].as_u64().unwrap_or_default() as usize].clone();
            if let Some(show) = step.get("show") {
                let mut params = json!({"kind": show["kind"], "title": show["title"]});
                match show["source"].as_str() {
                    Some("plugin") => params["plugin"] = json!("acme"),
                    _ => params["card"] = json!("a"),
                }
                cx.update(|_, cx| {
                    shell.update(cx, |shell, cx| {
                        shell.perform("core.notices.add", &params, cx)
                    })
                });
                redraw(cx);
                // The notice of the plugin is the newest toast, and the notice of the card a the notice of its status line.
                let id = cx.update(|_, cx| {
                    let model = shell.read(cx).model();
                    match show["source"].as_str() {
                        Some("plugin") => model.toasts_status()["toasts"][0]["id"].clone(),
                        _ => model
                            .card_line("a")
                            .map_or(Value::Null, |(_, entry)| json!(entry.id)),
                    }
                });
                let id = id
                    .as_str()
                    .unwrap_or_else(|| {
                        panic!("{}: the notice of {show} is not shown", each["name"])
                    })
                    .to_string();
                ids.push(id);
            } else if let Some(pointer) = step["pointer"].as_str() {
                let (id, kind) = (at(), step["place"].as_str().unwrap_or_default());
                let target = match pointer {
                    "on" => place(&binder, &id, kind).unwrap_or_else(|| {
                        panic!("the {kind} of {id} is not drawn when the pointer enters it")
                    }),
                    _ => point(px(1.), px(1.)),
                };
                cx.simulate_mouse_move(target, None, gpui_kit::Modifiers::none());
                redraw(cx);
                ids.push(String::new());
            } else if let Some(focus) = step["focus"].as_str() {
                match focus {
                    // The tab key moves the keyboard focus from stop to stop until it reaches the close control of the toast of
                    // the notice: the close mark of a card tab is a button of the same close name too, and it stands before the toast in the order.
                    "in" => {
                        let id = at();
                        let reached = (0..80).any(|_| {
                            cx.update(|window, cx| window.focus_next(cx));
                            redraw(cx);
                            let Some(close) = place(&binder, &id, "toast") else {
                                return false;
                            };
                            cx.update(|window, _| {
                                test_support::snapshots(window).into_iter().any(|snapshot| {
                                    snapshot.role() == Some(Role::Button)
                                        && snapshot.focused() == Some(true)
                                        && snapshot.label() == Some("닫기")
                                        && snapshot.bounds().contains(&close)
                                })
                            })
                        });
                        assert!(reached, "the tab key reaches no close control of a toast");
                    }
                    _ => {
                        cx.update(|window, cx| window.blur(cx));
                        redraw(cx);
                    }
                }
                ids.push(String::new());
            } else {
                // default: a step that is no other step lets time pass.
                let passed = step["advance"].as_i64().unwrap_or_default();
                PASSED.set(PASSED.get() + passed);
                cx.executor()
                    .advance_clock(Duration::from_millis(passed.unsigned_abs()));
                redraw(cx);
                ids.push(String::new());
            }
        }
        let (toasts, lines) = cx.update(|_, cx| {
            let model = shell.read(cx).model();
            let toasts: Vec<Value> = model.toasts_status()["toasts"]
                .as_array()
                .expect("the toasts of core.toasts")
                .iter()
                .map(|toast| json!({"kind": toast["kind"], "title": toast["title"], "count": toast["count"], "remaining": toast["remaining"]}))
                .collect();
            let lines: Vec<Value> = model
                .card_line("a")
                .map(|(_, entry)| json!({"card": "a", "title": counted_title(&entry.title, entry.count)}))
                .into_iter()
                .collect();
            (toasts, lines)
        });
        assert_eq!(Value::Array(toasts), each["toasts"], "{}", each["name"]);
        assert_eq!(Value::Array(lines), each["lines"], "{}", each["name"]);
    }
}

/// A press on a toast outside its controls moves no keyboard focus into the toast, as on the page, where the toast takes no focus, so
/// the toast is not held once the pointer left it; a press on its close control still gives that control the focus
/// ([places](../../../docs/spec/notifications.md#places)).
#[gpui_kit::test]
fn a_press_on_a_toast_outside_its_controls_moves_no_focus(app: &mut TestAppContext) {
    app.update(gpui_kit::init);
    PASSED.set(0);
    let (shell, binder, cx) = open(app, model());
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform(
                "core.notices.add",
                &json!({"kind": "info", "title": "sync done", "plugin": "acme"}),
                cx,
            )
        })
    });
    redraw(cx);
    let id = cx.update(|_, cx| shell.read(cx).model().toasts_status()["toasts"][0]["id"].clone());
    let id = id.as_str().expect("the toast of the notice").to_string();
    let close = place(&binder, &id, "toast").expect("the close control of the toast");
    // The body of the toast, left of its close control: no control is there.
    let body = point(close.x - px(24.), close.y);
    let focused = cx.update(|window, cx| window.focused(cx));

    cx.simulate_click(body, gpui_kit::Modifiers::none());
    redraw(cx);
    assert_eq!(
        cx.update(|window, cx| window.focused(cx)),
        focused,
        "a press on the body of a toast moved the keyboard focus"
    );
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, gpui_kit::Modifiers::none());
    redraw(cx);
    PASSED.set(PASSED.get() + 1000);
    cx.executor().advance_clock(Duration::from_millis(1000));
    redraw(cx);
    let remaining =
        cx.update(|_, cx| shell.read(cx).model().toasts_status()["toasts"][0]["remaining"].clone());
    assert_eq!(
        remaining,
        json!(3000),
        "the toast runs its timer once the pointer left it after a press on its body"
    );

    cx.simulate_mouse_down(
        close,
        gpui_kit::MouseButton::Left,
        gpui_kit::Modifiers::none(),
    );
    redraw(cx);
    let close_focused = cx.update(|window, _| {
        test_support::snapshots(window).into_iter().any(|snapshot| {
            snapshot.role() == Some(Role::Button)
                && snapshot.focused() == Some(true)
                && snapshot.label() == Some("닫기")
        })
    });
    assert!(
        close_focused,
        "a press on the close control of a toast gives it the focus"
    );
}
