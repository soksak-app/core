//! The notice center of a window ([notifications](../../../docs/spec/notifications.md)): `core.notices.add` gives a card or a plugin
//! a notice with the fields of `tab.notify` and refuses another value with -32602, `core.notices.progress` and `.done` set and end a
//! progress notice, `.read`, `.read-all`, `.clear` and `.clear-all` mark and remove entries, `.show` opens the center at an entry,
//! each error that the window shows is an unread error entry that its withdrawal marks read, focusing a card marks its notices read,
//! `core.notices` reports the entries in center order, and the window keeps the entries in `notices.json` through the host.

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
    commands::ModelCommand,
    notices::Clock,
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
        "exposes": {"command": [{"name": "acme.retry"}]}}),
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
            "group must be progress, today, yesterday or a day as YYYY-MM-DD, not \"last week\""
                .into()
        ))
    );
    run(
        &mut model,
        "core.notices.clear",
        json!({"group": "progress"}),
    )
    .expect("the clear");
    assert_eq!(entries(&model).len(), 2);
    run(&mut model, "core.notices.clear", json!({"group": "today"})).expect("the clear");
    assert_eq!(entries(&model), Vec::<Value>::new());
    add(
        &mut model,
        json!({"plugin": "acme", "kind": "info", "title": "Third"}),
    );
    run(&mut model, "core.notices.clear-all", json!({})).expect("the clear of all");
    assert_eq!(entries(&model), Vec::<Value>::new());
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
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| match name {
                _ if roles::is_read(name, &argument) => Ok(roles::status()),
                "appearance" => Ok(json!({"mode": "dark"})),
                "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
                "workspace" if argument["kind"] == "notices" => stored.clone(),
                "workspace" if argument["kind"] == "noticesPut" => {
                    writes
                        .lock()
                        .expect("the writes")
                        .push(argument["notices"].clone());
                    Ok(json!(1))
                }
                "compositionDeclare" | "presentSurfaces" | "log" => Ok(Value::Null),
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
    Window { shell, writes, cx }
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
