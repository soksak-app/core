//! The notice center of a window ([notifications](../../../docs/spec/notifications.md)): `core.notices.add` gives a card or a plugin
//! a notice with the fields of `tab.notify` and refuses another value with -32602, `core.notices.progress` and `.done` set and end a
//! progress notice, `.read`, `.read-all`, `.clear` and `.clear-all` mark and remove entries, `.show` opens the center at an entry,
//! each error that the window shows is an unread error entry that its withdrawal marks read, focusing a card marks its notices read,
//! `core.notices` reports the entries in center order, and the window keeps the entries in `notices.json` through the host. A card
//! notice shows on the status line of its card and merges with a shown notice of the same kind and title there, a warning or an error
//! of a card without the focus is also a toast, closing removes it from both and keeps its entry, a withdrawal marks its entry read,
//! and `core.grid` reports the notice of each card. `core.notices.filter` sets the filter of the center, no toast shows while the
//! center is open, its settings button opens the group Notices of the page Behavior, and the window draws the center with its filter segment,
//! its groups and its entries.

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use jiff::ZonedDateTime;
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    cards,
    commands::ModelCommand,
    components_notice::effective_reduce_motion,
    notices::{CardNotice, Clock, Notice, NoticePlace, SideNotice},
    registry::{Changed, INVALID_PARAMS},
    shell::{Model, Project, Shell},
};

/// NOW is the time of the window of the tests.
const NOW: &str = "2026-12-06T10:00:00+09:00[+09:00]";

/// now returns [NOW].
fn now() -> ZonedDateTime {
    NOW.parse().expect("the time of the tests")
}

/// model returns the model of a window at [NOW] that loaded the plugin acme, which declares the command acme.retry, and shows the
/// project p, whose space holds the card a with the active tab t1 of acme titled build and the focused card b.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let manifests = [
        json!({"id": "acme", "name": "Acme", "mark": "A", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"commands": [{"name": "acme.retry"}]}}),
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

/// run runs the command of the center command with params on model.
fn run(model: &mut Model, command: &str, params: Value) -> Result<Value, (i32, String)> {
    model
        .notice_command(command, &params)
        .map_err(|refusal| (refusal.code, refusal.message))
}

/// add adds the notice of params and returns its id.
fn add(model: &mut Model, params: Value) -> String {
    run(model, "core.notices.add", params)
        .expect("the added notice")
        .as_str()
        .expect("the id of the notice")
        .to_string()
}

/// entries returns the entries that `core.notices` reports.
fn entries(model: &Model) -> Vec<Value> {
    model.notices_status()["entries"]
        .as_array()
        .expect("the entries of core.notices")
        .clone()
}

/// entry returns the entry id that `core.notices` reports.
fn entry(model: &Model, id: &str) -> Value {
    entries(model)
        .into_iter()
        .find(|entry| entry["id"] == id)
        .unwrap_or_else(|| panic!("core.notices reports no entry {id}"))
}

#[test]
fn an_added_notice_of_a_card_or_a_plugin_is_an_unread_entry() {
    let mut model = model();
    let card = add(
        &mut model,
        json!({"card": "a", "kind": "warning", "title": "Build waits", "text": "confirm the deploy",
               "action": {"label": "확인", "command": "acme.retry", "params": {"step": 2}}}),
    );
    let plugin = add(
        &mut model,
        json!({"plugin": "acme", "kind": "success", "title": "Synced"}),
    );
    assert_ne!(card, plugin);
    assert_eq!(
        entry(&model, &card),
        json!({"id": card, "kind": "warning", "title": "Build waits", "text": "confirm the deploy",
               "source": {"kind": "card", "card": "a", "tab": "t1", "plugin": "acme", "label": "build"},
               "actions": [{"label": "확인", "command": "acme.retry", "params": {"step": 2}}],
               "at": "2026-12-06T10:00:00.000+09:00", "count": 1, "read": false})
    );
    assert_eq!(
        entry(&model, &plugin)["source"],
        json!({"kind": "plugin", "plugin": "acme"})
    );
    assert_eq!(entry(&model, &plugin)["text"], "");
    let status = model.notices_status();
    assert_eq!(
        (
            &status["open"],
            &status["style"],
            &status["filter"],
            &status["unread"],
            &status["problems"],
            &status["shown"]
        ),
        (
            &json!(false),
            &json!("popover"),
            &json!("all"),
            &json!(2),
            &json!(true),
            &Value::Null
        )
    );
    // An info notice writes the notice line of the log, and an error notice its error line.
    let lines: Vec<Value> = model
        .events
        .iter()
        .map(|event| event.fields.clone())
        .collect();
    assert!(
        lines.contains(
            &json!({"where": "plugin acme", "text": "notice success: plugin acme: Synced"})
        ),
        "{lines:?}"
    );
}

#[test]
fn a_notice_that_tab_notify_refuses_fails_with_invalid_params() {
    let mut model = model();
    let refusals = [
        (
            json!({"kind": "info", "title": "t"}),
            "a notice names exactly one of card and plugin",
        ),
        (
            json!({"card": "a", "plugin": "acme", "kind": "info", "title": "t"}),
            "a notice names exactly one of card and plugin",
        ),
        (
            json!({"card": "z", "kind": "info", "title": "t"}),
            "card z does not exist",
        ),
        (
            json!({"plugin": "nobody", "kind": "info", "title": "t"}),
            "plugin nobody does not exist",
        ),
        (
            json!({"plugin": "acme", "kind": "notice", "title": "t"}),
            "kind must be one of success, info, warning, error, progress, not \"notice\"",
        ),
        (
            json!({"plugin": "acme", "kind": "info", "title": ""}),
            "title must be 1 to 120 characters without control characters",
        ),
        (
            json!({"plugin": "acme", "kind": "info", "title": "a\nb"}),
            "title must be 1 to 120 characters without control characters",
        ),
        (
            json!({"plugin": "acme", "kind": "info", "title": "x".repeat(121)}),
            "title must be 1 to 120 characters without control characters",
        ),
        (
            json!({"plugin": "acme", "kind": "info", "title": "t", "text": "x".repeat(1025)}),
            "text must be 0 to 1024 characters without control characters",
        ),
        (
            json!({"plugin": "acme", "kind": "info", "title": "t", "action": {"label": "x".repeat(25), "command": "acme.retry"}}),
            "the label of an action must be 1 to 24 characters without control characters",
        ),
        (
            json!({"plugin": "acme", "kind": "info", "title": "t", "action": {"label": "go", "command": "acme.other"}}),
            "the action command acme.other is not a command that plugin acme declares",
        ),
        (
            json!({"plugin": "acme", "kind": "info", "title": "t", "system": "yes"}),
            "system must be a boolean, not \"yes\"",
        ),
    ];
    for (params, message) in refusals {
        assert_eq!(
            run(&mut model, "core.notices.add", params.clone()),
            Err((INVALID_PARAMS, message.to_string())),
            "{params}"
        );
    }
    assert_eq!(entries(&model), Vec::<Value>::new());
}

#[test]
fn a_progress_notice_takes_its_progress_and_ends_as_success_or_error() {
    let mut model = model();
    let id = add(
        &mut model,
        json!({"plugin": "acme", "kind": "progress", "title": "Indexing"}),
    );
    assert_eq!(entry(&model, &id)["progress"], Value::Null);
    run(
        &mut model,
        "core.notices.progress",
        json!({"id": id, "progress": 0.25}),
    )
    .expect("the progress");
    assert_eq!(entry(&model, &id)["progress"], json!(0.25));
    assert_eq!(
        run(
            &mut model,
            "core.notices.progress",
            json!({"id": id, "progress": 1.5})
        ),
        Err((
            INVALID_PARAMS,
            "progress must be a number from 0 to 1 or null, not 1.5".into()
        ))
    );
    assert_eq!(
        run(
            &mut model,
            "core.notices.done",
            json!({"id": id, "kind": "info", "title": "Indexed"})
        ),
        Err((
            INVALID_PARAMS,
            "kind must be success or error, not \"info\"".into()
        ))
    );
    run(
        &mut model,
        "core.notices.done",
        json!({"id": id, "kind": "success", "title": "Indexed"}),
    )
    .expect("the end");
    let ended = entry(&model, &id);
    assert_eq!(
        (&ended["kind"], &ended["title"]),
        (&json!("success"), &json!("Indexed"))
    );
    assert!(ended.get("progress").is_none(), "{ended}");
    assert_eq!(
        run(
            &mut model,
            "core.notices.progress",
            json!({"id": id, "progress": 0.5})
        ),
        Err((
            INVALID_PARAMS,
            format!(
                "core.notices.progress: notice {id} is a success notice, not a progress notice"
            )
        ))
    );
    assert_eq!(
        run(
            &mut model,
            "core.notices.done",
            json!({"id": "none", "kind": "error", "title": "x"})
        ),
        Err((
            INVALID_PARAMS,
            "core.notices.done: notice none is not in the notice center".into()
        ))
    );
}

#[test]
fn the_entries_are_marked_read_and_cleared_by_group() {
    let mut model = model();
    let first = add(
        &mut model,
        json!({"plugin": "acme", "kind": "info", "title": "First"}),
    );
    let running = add(
        &mut model,
        json!({"plugin": "acme", "kind": "progress", "title": "Running"}),
    );
    let second = add(
        &mut model,
        json!({"plugin": "acme", "kind": "error", "title": "Second"}),
    );
    // The progress entries come first, then the other entries newest first.
    let order: Vec<Value> = entries(&model)
        .iter()
        .map(|entry| entry["id"].clone())
        .collect();
    assert_eq!(order, [json!(running), json!(second), json!(first)]);
    run(&mut model, "core.notices.read", json!({"id": second})).expect("the read");
    assert_eq!(entry(&model, &second)["read"], true);
    assert_eq!(model.notices_status()["problems"], false);
    assert_eq!(
        run(&mut model, "core.notices.read", json!({"id": "none"})),
        Err((
            INVALID_PARAMS,
            "notice none is not in the notice center".into()
        ))
    );
    run(&mut model, "core.notices.read-all", json!({})).expect("the read of all");
    assert_eq!(model.notices_status()["unread"], 0);
    assert_eq!(
        run(
            &mut model,
            "core.notices.clear",
            json!({"group": "last week"})
        ),
        Err((
            INVALID_PARAMS,
            "group last week is not today, yesterday or a day".into()
        ))
    );
    // A progress entry ends with its work, so no clear removes it.
    assert_eq!(
        run(
            &mut model,
            "core.notices.clear",
            json!({"group": "progress"})
        ),
        Err((
            INVALID_PARAMS,
            "group progress is not today, yesterday or a day".into()
        ))
    );
    run(&mut model, "core.notices.clear", json!({"group": "today"})).expect("the clear");
    let left = |model: &Model| -> Vec<Value> {
        entries(model)
            .iter()
            .map(|entry| entry["id"].clone())
            .collect()
    };
    assert_eq!(left(&model), [json!(running)]);
    add(
        &mut model,
        json!({"plugin": "acme", "kind": "info", "title": "Third"}),
    );
    run(&mut model, "core.notices.clear-all", json!({})).expect("the clear of all");
    assert_eq!(left(&model), [json!(running)]);
}

#[test]
fn a_show_opens_the_center_at_its_entry_until_the_entry_leaves() {
    let mut model = model();
    let id = add(
        &mut model,
        json!({"plugin": "acme", "kind": "info", "title": "Shown"}),
    );
    assert_eq!(
        run(&mut model, "core.notices.show", json!({"id": "none"})),
        Err((
            INVALID_PARAMS,
            "notice none is not in the notice center".into()
        ))
    );
    run(&mut model, "core.notices.show", json!({"id": id})).expect("the show");
    let status = model.notices_status();
    assert_eq!(
        (&status["open"], &status["shown"]),
        (&json!(true), &json!(id))
    );
    run(&mut model, "core.notices.clear-all", json!({})).expect("the clear of all");
    assert_eq!(model.notices_status()["shown"], Value::Null);
}

#[test]
fn a_shown_error_is_an_error_entry_that_its_withdrawal_marks_read() {
    let mut model = model();
    model.fail(
        "home project /p",
        "core.home.open: the folder is gone".into(),
    );
    let failure = model.failures[0].clone();
    let shown = entry(&model, &failure.notice);
    assert_eq!(
        (
            &shown["kind"],
            &shown["title"],
            &shown["text"],
            &shown["source"],
            &shown["read"]
        ),
        (
            &json!("error"),
            &json!("core.home.open"),
            &json!("the folder is gone"),
            &json!({"kind": "core"}),
            &json!(false)
        )
    );
    // Closing the toast keeps the entry unread.
    model
        .run(ModelCommand::NoticesClose, &json!({"id": failure.notice}))
        .expect("the close");
    assert_eq!(model.failures, []);
    assert_eq!(entry(&model, &failure.notice)["read"], false);
    assert_eq!(
        model.run(ModelCommand::NoticesClose, &json!({"id": failure.notice})),
        Err(format!("notice {} is not shown", failure.notice))
    );
    // A missing folder that recovers withdraws its error, which marks the entry read.
    let round = model.folder_round().expect("a round of the folder checks");
    model.settle_folder("/projects/p", round[0].1, Some("no such folder".into()));
    let withdrawn = model.failures[0].notice.clone();
    model.settle_folder("/projects/p", round[0].1, None);
    assert_eq!(model.failures, []);
    assert_eq!(entry(&model, &withdrawn)["read"], true);
}

/// A show of a place with the text that the place showed last is a redraw of its own occurrence: it writes no log line, adds no
/// count and changes no notice, so a redraw that the change of a notice starts ends after one pass; another text of the place, or
/// the text that it showed before its last, is a new occurrence ([notices](../../../docs/spec/notifications.md#notices)).
#[test]
fn a_show_of_the_text_that_its_place_shows_last_is_a_redraw_of_its_occurrence() {
    let mut model = model();
    let records = |model: &Model| {
        model
            .events
            .iter()
            .filter(|event| event.event == "workbench.record.error")
            .count()
    };
    model.fail("surface placement", "the host refused the layout".into());
    let (shown, written) = (model.failures.clone(), records(&model));
    let id = shown[0].notice.clone();
    model.fail("surface placement", "the host refused the layout".into());
    assert_eq!(model.failures, shown, "a redraw shows no other error");
    assert_eq!(records(&model), written, "a redraw writes no log line");
    assert_eq!(entry(&model, &id)["title"], "the host refused the layout");

    model.fail("surface placement", "the host refused the layout again".into());
    assert_eq!(model.failures.len(), 2, "another text is a new occurrence");
    model.fail("surface placement", "the host refused the layout".into());
    assert_eq!(
        model.failures.len(),
        3,
        "the text that the place showed before its last is a new occurrence"
    );
    assert_eq!(records(&model), written + 2);
}

/// A stored entry whose `at` is no ISO 8601 time is refused when the window reads it, and the `at` of a notice that the window
/// makes from its clock parses, so a notice never stops a frame on its time.
#[test]
fn a_stored_entry_whose_at_is_no_time_is_refused_and_a_made_notice_keeps_a_time() {
    let stored = json!({"id": "n1", "kind": "error", "title": "Title", "text": "Text",
        "source": {"kind": "core"}, "actions": [], "at": "yesterday", "count": 1, "read": false});
    let refused = Notice::read(&stored).expect_err("an entry whose at is no time");
    assert!(
        refused.starts_with("the entry n1: the at \"yesterday\" is no ISO 8601 time:"),
        "{refused}"
    );
    let mut model = model();
    let id = add(&mut model, json!({"card": "a", "kind": "info", "title": "On a"}));
    let at = entry(&model, &id)["at"]
        .as_str()
        .expect("the at of the entry")
        .to_string();
    at.parse::<jiff::Timestamp>()
        .expect("the at of a notice that the window makes is a time");
}

#[test]
fn focusing_a_card_marks_its_notices_read() {
    let mut model = model();
    let a = add(
        &mut model,
        json!({"card": "a", "kind": "info", "title": "On a"}),
    );
    let b = add(
        &mut model,
        json!({"card": "b", "kind": "info", "title": "On b"}),
    );
    model.appearance = Some("dark".into());
    model
        .card_command(
            "core.card.focus",
            &json!({"card": "a"}),
            &Binder::default(),
            Some(size(px(1000.), px(700.))),
        )
        .expect("the focus");
    assert_eq!(
        (
            entry(&model, &a)["read"].clone(),
            entry(&model, &b)["read"].clone()
        ),
        (json!(true), json!(false))
    );
}

/// Window is a window of the tests: its shell, the document that the host answers for `notices.json` and the `noticesPut` writes
/// that the host received.
struct Window<'a> {
    shell: Entity<Shell>,
    binder: Rc<Binder>,
    writes: Arc<Mutex<Vec<Value>>>,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of the model of the tests whose host answers stored for `workspace {kind: notices}` and records each
/// `noticesPut`, reads the file and draws a frame.
fn open(app: &mut TestAppContext, stored: Result<Value, String>, model: Model) -> Window<'_> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let writes = Arc::new(Mutex::new(Vec::new()));
    let (shell, cx) = app.add_window_view({
        let writes = writes.clone();
        let binder = binder.clone();
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                // The tab state store that the window reads when it opens is empty.
                "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
                // The tab files that the window lists when it opens are none.
                "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
                "workspace" if argument["kind"] == "notices" => stored.clone(),
                "workspace" if argument["kind"] == "noticesPut" => {
                    writes
                        .lock()
                        .expect("the writes")
                        .push(argument["notices"].clone());
                    Ok(json!(1))
                }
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
    Window {
        shell,
        binder,
        writes,
        cx,
    }
}

/// redraw runs the pending work of the window and draws the next frame, after which the window writes what changed.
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

impl Window<'_> {
    /// perform runs command with params as an element of the window runs it.
    fn perform(&mut self, command: &str, params: Value) {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
        redraw(self.cx);
    }

    /// status reads core.notices.
    fn status(&mut self) -> Value {
        let changed: Changed = Rc::new(|_, _| {});
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| {
                shell.update(cx, |shell, _| {
                    shell.status("status.get", &json!({"name": "core.notices"}), &changed)
                })
            })
            .expect("the status core.notices")
    }

    /// failures returns the place and the text of each error that the window shows.
    fn failures(&mut self) -> Vec<(String, String)> {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell
                .read(cx)
                .model()
                .failures
                .iter()
                .map(|failure| (failure.place.clone(), failure.text.clone()))
                .collect()
        })
    }

    /// writes returns the lists that the window wrote to `notices.json`.
    fn writes(&self) -> Vec<Value> {
        self.writes.lock().expect("the writes").clone()
    }
}

/// stored_entry returns a stored info entry id of the plugin acme at at.
fn stored_entry(id: &str, kind: &str, at: &str) -> Value {
    json!({"id": id, "kind": kind, "title": id, "text": "", "source": {"kind": "plugin", "plugin": "acme"}, "actions": [],
           "at": at, "count": 1, "read": true})
}

#[gpui_kit::test]
fn the_window_reads_the_stored_entries_and_writes_each_change(app: &mut TestAppContext) {
    let stored = json!({"format": 2, "notices": [
        stored_entry("kept", "info", "2026-12-05T09:00:00.000+09:00"),
        stored_entry("old", "info", "2026-11-28T09:00:00.000+09:00"),
        stored_entry("old-error", "error", "2026-11-01T09:00:00.000+09:00"),
    ]});
    let mut window = open(app, Ok(stored), model());
    // The entry of an info notice leaves 7 days after its at, and an error stays.
    let ids: Vec<Value> = window.status()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].clone())
        .collect();
    assert_eq!(ids, [json!("kept"), json!("old-error")]);
    assert_eq!(
        window.writes().len(),
        1,
        "the read that removed an entry writes the file"
    );
    window.perform(
        "core.notices.add",
        json!({"plugin": "acme", "kind": "info", "title": "Added"}),
    );
    let written = window.writes().last().cloned().expect("a write");
    assert_eq!(written.as_array().unwrap().len(), 3);
    assert_eq!(written[2]["title"], "Added");
    let before = window.writes().len();
    window.perform("core.notices.read-all", json!({}));
    assert_eq!(window.writes().len(), before + 1);
    assert!(
        window
            .writes()
            .last()
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["read"] == true)
    );
    assert_eq!(window.failures(), []);
}

#[gpui_kit::test]
fn a_stored_entry_of_another_form_refuses_the_file_and_the_window_writes_nothing(
    app: &mut TestAppContext,
) {
    let mut card = stored_entry("card", "info", "2026-12-05T09:00:00.000+09:00");
    card["source"] = json!({"kind": "card", "card": "a", "tab": "t1", "plugin": "acme"});
    let mut window = open(app, Ok(json!({"format": 2, "notices": [card]})), model());
    assert_eq!(
        window.failures(),
        [(
            "notices.json".to_string(),
            "notices.json: the entry card: the source is {\"kind\":\"card\",\"card\":\"a\",\"tab\":\"t1\",\"plugin\":\"acme\"}".to_string()
        )]
    );
    window.perform(
        "core.notices.add",
        json!({"plugin": "acme", "kind": "info", "title": "Added"}),
    );
    assert_eq!(window.writes(), Vec::<Value>::new());
    assert_eq!(window.status()["entries"].as_array().unwrap().len(), 2);
}

/// card_notice returns the notice of kind with title and text of the tab tab of the card card.
fn card_notice(card: &str, tab: &str, kind: &str, title: &str, text: &str) -> CardNotice {
    CardNotice {
        card: card.into(),
        tab: tab.into(),
        kind: kind.into(),
        title: title.into(),
        text: text.into(),
        actions: Vec::new(),
    }
}

/// line returns the id, the kind and the title of the notice that the status line of the card card shows.
fn line(model: &Model, card: &str) -> Option<(String, String, String)> {
    model
        .card_line(card)
        .map(|(_, entry)| (entry.id.clone(), entry.kind.clone(), entry.title.clone()))
}

#[test]
fn a_card_notice_shows_on_its_status_line_and_merges_by_kind_and_title() {
    let mut model = model();
    let full = model
        .give_card_notice(card_notice("a", "t1", "warning", "Disk full", "90%"))
        .expect("the notice");
    let again = model
        .give_card_notice(card_notice("a", "t1", "warning", "Disk full", "95%"))
        .expect("the merged notice");
    assert_eq!(again, full, "the same kind and title merge on the card");
    assert_eq!(
        (
            &entry(&model, &full)["count"],
            &entry(&model, &full)["text"]
        ),
        (&json!(2), &json!("95%"))
    );
    assert_eq!(entries(&model).len(), 1);
    let other_card = model
        .give_card_notice(card_notice("b", "t2", "warning", "Disk full", ""))
        .expect("the notice of b");
    let other_kind = model
        .give_card_notice(card_notice("a", "t1", "error", "Disk full", ""))
        .expect("the error of a");
    assert_ne!(other_card, full, "another card keeps its own notice");
    assert_ne!(other_kind, full, "another kind is another notice");
    assert_eq!(
        line(&model, "a"),
        Some((other_kind.clone(), "error".into(), "Disk full".into())),
        "the status line shows the newest notice of the card"
    );
    assert_eq!(
        entry(&model, &other_kind)["source"],
        json!({"kind": "card", "card": "a", "tab": "t1", "plugin": "acme", "label": "build"})
    );
    assert_eq!(
        model.give_card_notice(card_notice("z", "t1", "info", "Lost", "")),
        Err("card z does not exist".to_string())
    );
    assert_eq!(
        model.give_card_notice(card_notice("a", "t2", "info", "Lost", "")),
        Err("card a holds no tab t2".to_string())
    );
    assert_eq!(
        model.give_card_notice(card_notice("a", "t1", "loud", "Lost", "")),
        Err(
            "kind must be one of success, info, warning, error, progress, not \"loud\"".to_string()
        )
    );
    // core.notices.add gives a card notice through the same path, so it merges with the shown notice.
    let added = add(
        &mut model,
        json!({"card": "a", "kind": "error", "title": "Disk full"}),
    );
    assert_eq!(added, other_kind);
    assert_eq!(entry(&model, &added)["count"], json!(2));
}

#[test]
fn a_problem_of_a_card_without_the_focus_is_a_toast_until_it_is_closed() {
    let mut model = model();
    let warning = model
        .give_card_notice(card_notice("a", "t1", "warning", "Build waits", ""))
        .expect("the warning of a");
    model
        .give_card_notice(card_notice("a", "t1", "info", "Built", ""))
        .expect("the info of a");
    model
        .give_card_notice(card_notice("b", "t2", "error", "Logs lost", ""))
        .expect("the error of the focused card b");
    assert_eq!(
        model.toasts_status()["toasts"],
        json!([{"id": warning, "kind": "warning", "title": "Build waits", "count": 1, "remaining": null}]),
        "only a warning or an error of a card without the focus is a toast"
    );
    assert_eq!(
        model.toasts()[0].card.as_deref(),
        Some("a"),
        "the toast focuses its card"
    );
    model
        .run(ModelCommand::NoticesClose, &json!({"id": warning}))
        .expect("the close");
    assert_eq!(model.toasts_status()["toasts"], json!([]));
    assert_eq!(
        line(&model, "a").map(|(_, kind, _)| kind),
        Some("info".to_string()),
        "the status line shows the newest notice that is not closed"
    );
    assert_eq!(
        entry(&model, &warning)["read"],
        json!(false),
        "the entry stays"
    );
    assert_eq!(
        model.run(ModelCommand::NoticesClose, &json!({"id": warning})),
        Err(format!("notice {warning} is not shown"))
    );
}

#[test]
fn a_withdrawn_card_notice_leaves_its_line_and_its_entry_is_read() {
    let mut model = model();
    let first = model
        .give_card_notice(card_notice("a", "t1", "error", "Lint failed", ""))
        .expect("the error");
    let second = model
        .give_card_notice(card_notice("a", "t1", "warning", "Slow", ""))
        .expect("the warning");
    assert!(model.withdraw_card_notice(&second));
    assert!(
        !model.withdraw_card_notice(&second),
        "a second withdrawal finds no line"
    );
    assert_eq!(entry(&model, &second)["read"], json!(true));
    assert_eq!(line(&model, "a").map(|(id, _, _)| id), Some(first.clone()));
    model.withdraw_tab_notices("t1");
    assert_eq!(line(&model, "a"), None);
    assert_eq!(entry(&model, &first)["read"], json!(true));
    assert_eq!(entries(&model).len(), 2, "the center keeps both entries");
}

#[test]
fn the_grid_reports_the_notice_of_each_card_in_place_of_its_status() {
    let mut model = model();
    model.appearance = Some("dark".into());
    let id = model
        .give_card_notice(card_notice("a", "t1", "warning", "Build waits", ""))
        .expect("the notice");
    let grid =
        cards::grid(&model, &Binder::default(), Some(size(px(1000.), px(700.)))).expect("the grid");
    let card = |id: &str| {
        grid["cards"]
            .as_array()
            .expect("the cards")
            .iter()
            .find(|card| card["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("the grid reports no card {id}"))
    };
    assert_eq!(
        (&card("a")["notice"], &card("a")["status"]),
        (
            &json!({"id": id, "kind": "warning", "title": "Build waits"}),
            &Value::Null
        )
    );
    assert_eq!(
        (&card("b")["notice"], &card("b")["status"]),
        (&Value::Null, &json!(""))
    );
}

/// The notice line of a card stands in cardLineHold of the spec across the status line, as the page draws `.card__line-hold` in the
/// foot (flex 0 0 auto, the full width): the line starts at the side padding u-4 of the status line, is `notice-line-h` high, stands in
/// the middle of the status line and ends inside its padding (docs/spec/notifications.md#card-status-line).
#[gpui_kit::test]
fn the_card_notice_line_stands_in_its_holder_as_on_the_page(app: &mut TestAppContext) {
    let mut window = open(app, Ok(Value::Null), model());
    window.perform(
        "core.notices.add",
        json!({"card": "a", "kind": "warning", "title": "Build waits", "text": "confirm"}),
    );
    let tree = window.binder.tree();
    let bounds = |name: &str| {
        tree.iter()
            .find(|element| element.name == name && element.item == "a")
            .and_then(|element| element.bounds)
            .unwrap_or_else(|| panic!("{name} of a is not drawn"))
    };
    let (status, line) = (bounds("core.card.status"), bounds("core.card.notice"));
    let d = soksak_workbench_gpuikit::declarations::declarations();
    let pad = f32::from(d.length("u-4"));
    let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() <= 0.5, "{what}: {a} is not {b}");
    near(
        f32::from(line.size.height),
        f32::from(d.length("notice-line-h")),
        "the line height",
    );
    near(
        f32::from(line.origin.x),
        f32::from(status.origin.x) + pad,
        "the start of the line",
    );
    // The status line draws its top border, so the middle of its content lies half a border width below the middle of its box.
    assert!(
        (f32::from(line.center().y) - f32::from(status.center().y)).abs() <= 1.,
        "the line stands in the middle of the status line"
    );
    assert!(
        f32::from(line.origin.x + line.size.width)
            <= f32::from(status.origin.x + status.size.width) - pad + 0.5,
        "the line ends inside the padding of the status line"
    );
}

#[gpui_kit::test]
fn the_window_draws_a_card_notice_on_its_status_line_and_as_a_toast(app: &mut TestAppContext) {
    let mut window = open(app, Ok(Value::Null), model());
    window.perform(
        "core.notices.add",
        json!({"card": "a", "kind": "warning", "title": "Build waits", "text": "confirm",
               "action": {"label": "확인", "command": "acme.retry"}}),
    );
    let id = window.status()["entries"][0]["id"]
        .as_str()
        .expect("the id")
        .to_string();
    let tree = window.binder.tree();
    let named = |name: &str| {
        tree.iter()
            .filter(|element| element.name == name)
            .collect::<Vec<_>>()
    };
    assert_eq!(named("core.card.notice").len(), 1, "the status line of a");
    assert_eq!(
        named("core.notices.action").len(),
        2,
        "the action of the line and the action 카드로 가기 of the toast"
    );
    assert_eq!(
        named("core.notices.close").len(),
        2,
        "the close controls of the line and of the toast"
    );
    let close = named("core.notices.close")[0]
        .press
        .clone()
        .expect("the close press");
    window.cx.update(|window, cx| close(window, cx));
    redraw(window.cx);
    let tree = window.binder.tree();
    assert!(
        !tree
            .iter()
            .any(|element| element.name == "core.card.notice"),
        "the closed notice leaves the status line"
    );
    assert!(
        !tree
            .iter()
            .any(|element| element.name == "core.notices.close"),
        "the closed notice leaves the toasts"
    );
    assert_eq!(window.status()["entries"][0]["id"], json!(id));
    assert_eq!(window.failures(), []);
}

#[test]
fn the_filter_of_the_center_takes_a_declared_filter_and_an_open_center_hides_the_toasts() {
    let mut model = model();
    run(
        &mut model,
        "core.notices.filter",
        json!({"filter": "problems"}),
    )
    .expect("the filter");
    assert_eq!(model.notices_status()["filter"], "problems");
    assert_eq!(
        run(&mut model, "core.notices.filter", json!({"filter": "loud"})),
        Err((
            INVALID_PARAMS,
            "filter must be all, problems or progress, not \"loud\"".into()
        ))
    );
    assert_eq!(model.notices_status()["filter"], "problems");
    model
        .give_card_notice(card_notice("a", "t1", "warning", "Build waits", ""))
        .expect("the warning of a");
    assert_eq!(model.toasts().len(), 1);
    model.open_center();
    assert_eq!(
        model.toasts(),
        [],
        "no toast appears while the center is open"
    );
    model.notices.open = false;
    assert_eq!(model.toasts().len(), 1);
}

#[test]
fn the_settings_button_of_the_center_opens_the_group_of_the_notices() {
    let mut model = model();
    assert_eq!(
        model.run(
            ModelCommand::SettingsTabNav,
            &json!({"page": "behavior", "group": "sounds"})
        ),
        Err("core.settings-tab.nav: no group sounds on the settings page behavior".to_string())
    );
    assert!(!model.settings.open, "a refused group opens nothing");
    model
        .run(
            ModelCommand::SettingsTabNav,
            &json!({"page": "behavior", "group": "notices"}),
        )
        .expect("the nav");
    assert_eq!(
        (
            model.settings.open,
            model.settings.front,
            model.settings.page.as_str()
        ),
        (true, true, "behavior")
    );
}

#[gpui_kit::test]
fn the_window_draws_the_center_with_its_filter_groups_and_entries(app: &mut TestAppContext) {
    let mut window = open(app, Ok(Value::Null), model());
    window.perform(
        "core.notices.add",
        json!({"plugin": "acme", "kind": "progress", "title": "Indexing"}),
    );
    window.perform(
        "core.notices.add",
        json!({"plugin": "acme", "kind": "info", "title": "Synced"}),
    );
    window.perform(
        "core.notices.add",
        json!({"card": "a", "kind": "warning", "title": "Build waits",
               "action": {"label": "확인", "command": "acme.retry"}}),
    );
    window.perform("core.notices.toggle", json!({}));
    let tree = window.binder.tree();
    let named = |name: &str| {
        tree.iter()
            .filter(|element| element.name == name)
            .collect::<Vec<_>>()
    };
    let texts = |name: &str| {
        named(name)
            .iter()
            .map(|element| element.facts.text.clone().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    assert_eq!(named("core.notices.panel").len(), 1);
    assert_eq!(
        texts("core.notices.filter"),
        ["전체 3", "오류·경고 1", "진행 중 1"]
    );
    for name in [
        "core.notices.read-all",
        "core.notices.settings",
        "core.notices.toggle",
        "core.notices.quiet",
        "core.notices.clear-all",
    ] {
        assert_eq!(named(name).len(), 1, "{name}");
    }
    assert_eq!(
        texts("core.notices.clear"),
        ["지우기", "지우기"],
        "the groups 진행 중 and 오늘"
    );
    assert_eq!(named("core.notices.entry").len(), 3);
    assert_eq!(
        named("core.notices.ring").len(),
        1,
        "the progress entry turns"
    );
    assert_eq!(
        named("core.notices.action").len(),
        2,
        "the actions of the line and of the entry, and no toast while the center is open"
    );
    assert_eq!(
        named("core.notices.close").len(),
        3,
        "the close controls of the line, of the entry of the card notice and of the entry of Synced, which shows as a toast"
    );
    let press = |name: &str, index: usize| {
        named(name)[index]
            .press
            .clone()
            .unwrap_or_else(|| panic!("{name} has no press"))
    };
    let (problems, settings) = (
        press("core.notices.filter", 1),
        press("core.notices.settings", 0),
    );
    window.cx.update(|window, cx| problems(window, cx));
    redraw(window.cx);
    assert_eq!(window.status()["filter"], "problems");
    let shown = window
        .binder
        .tree()
        .iter()
        .filter(|element| element.name == "core.notices.entry")
        .count();
    assert_eq!(shown, 1, "the filter problems shows the warning only");
    window.cx.update(|window, cx| settings(window, cx));
    redraw(window.cx);
    let shell = window.shell.clone();
    let opened = window.cx.update(|_, cx| {
        let settings = &shell.read(cx).model().settings;
        (settings.open, settings.page.clone())
    });
    assert_eq!(opened, (true, "behavior".to_string()));
    assert_eq!(window.failures(), []);
}

/// The override of the application decides the reduced motion of the notice ring when one is set, and the platform value applies when
/// none is set, by the rule of `effectiveReduceMotion` of mygo (docs/spec/endpoint.md#diagnostic-builds).
#[test]
fn the_motion_override_decides_the_ring_and_null_reads_the_platform_value() {
    assert!(effective_reduce_motion(None, true));
    assert!(!effective_reduce_motion(None, false));
    assert!(effective_reduce_motion(Some(true), false));
    assert!(!effective_reduce_motion(Some(false), true));
}

/// side_notice returns the warning with title of the sidebar sidebar of the card card from the plugin acme.
fn side_notice(sidebar: &str, card: Option<&str>, kind: &str, title: &str) -> SideNotice {
    SideNotice {
        sidebar: sidebar.into(),
        card: card.map(str::to_string),
        plugin: "acme".into(),
        kind: kind.into(),
        title: title.into(),
        text: String::new(),
        actions: Vec::new(),
    }
}

#[test]
fn a_sidebar_notice_shows_on_the_status_line_of_its_sidebar_until_it_is_closed() {
    // The model holds the shown notices of each sidebar, as it holds those of each card, and the status line of the sidebar
    // `<card>:<side>` shows the newest of them (docs/spec/notifications.md#sidebar-notice, F1987-15.12).
    let mut model = model();
    let first = model
        .give_sidebar_notice(side_notice("a:left", Some("a"), "warning", "gone"))
        .expect("the notice");
    let newer = model
        .give_sidebar_notice(side_notice("a:left", Some("a"), "error", "broken"))
        .expect("the newer notice");
    model
        .give_sidebar_notice(side_notice("a:right", Some("a"), "warning", "other"))
        .expect("the notice of the other side");
    let shown =
        |model: &Model, sidebar: &str| model.sidebar_line(sidebar).map(|entry| entry.id.clone());
    assert_eq!(shown(&model, "a:left"), Some(newer.clone()));
    assert_eq!(
        entry(&model, &first)["source"],
        json!({"kind": "sidebar", "sidebar": "a:left", "card": "a", "plugin": "acme"})
    );
    assert_eq!(
        model.card_line("a").map(|(_, entry)| entry.id.clone()),
        None,
        "a sidebar notice is not on the card line"
    );
    model.close_notice(&newer).expect("the close");
    assert_eq!(shown(&model, "a:left"), Some(first.clone()));
    model.close_notice(&first).expect("the close");
    assert_eq!(shown(&model, "a:left"), None);
    assert!(shown(&model, "a:right").is_some());
    assert_eq!(entries(&model).len(), 3, "a closed notice keeps its entry");
}

/// later returns the time 7 seconds after [NOW], past the time that a `success` or `info` status line shows.
fn later() -> ZonedDateTime {
    now()
        .checked_add(jiff::SignedDuration::from_millis(7000))
        .expect("the later time")
}

#[test]
fn a_card_sidebar_notice_is_a_toast_that_goes_to_its_card_and_a_window_sidebar_notice_is_none() {
    // A warning of a card sidebar whose card lacks the focus is a toast with the action Go to card, which runs core.card.focus of its
    // card, as page and mygo give it; the notice of a window sidebar is never a toast
    // (docs/spec/notifications.md#sidebar-notice, F1987-15.14).
    let mut model = model();
    let card = model
        .give_sidebar_notice(side_notice("a:left", Some("a"), "warning", "gone"))
        .expect("the notice");
    let window = model
        .give_sidebar_notice(side_notice("left", None, "warning", "far"))
        .expect("the notice of a window sidebar");
    let toasts = model.toasts();
    let toast = toasts
        .iter()
        .find(|toast| toast.id == card)
        .expect("the toast of the card sidebar");
    assert_eq!(toast.card.as_deref(), Some("a"));
    assert!(!toasts.iter().any(|toast| toast.id == window));
}

#[test]
fn an_info_sidebar_notice_leaves_its_line_after_its_time_unless_a_place_holds_it() {
    // The status line of a sidebar runs the timer of a card status line: `success` and `info` leave after LINE_MS, and the pointer or
    // the focus on the line holds it (docs/spec/notifications.md#places, F1987-15.14).
    let mut model = model();
    let info = model
        .give_sidebar_notice(side_notice("a:left", Some("a"), "info", "synced"))
        .expect("the info");
    let held = model
        .give_sidebar_notice(side_notice("a:right", Some("a"), "info", "held"))
        .expect("the held info");
    let warning = model
        .give_sidebar_notice(side_notice("b:left", Some("b"), "warning", "gone"))
        .expect("the warning");
    model.hold_notice(&held, NoticePlace::Line, true);
    model.clock = Clock(later);
    assert!(model.end_timers(), "the info line ended");
    let shown =
        |model: &Model, sidebar: &str| model.sidebar_line(sidebar).map(|entry| entry.id.clone());
    assert_eq!(shown(&model, "a:left"), None, "{info} left its line");
    assert_eq!(shown(&model, "a:right"), Some(held), "a held line stays");
    assert_eq!(
        shown(&model, "b:left"),
        Some(warning),
        "a warning waits for the person"
    );
}
