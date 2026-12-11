//! The errors of the tabs of the gpuikit workbench ([tab reports](../../../docs/spec/plugins.md#tab-reports)): the view call
//! `tab.error` sets and removes the error of the tab of the view, `core.grid` reports it as `error` of the tab, the close of the tab
//! withdraws it, and a refused save gives the text Could not save · <command>: <cause>, in the language of the page.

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
    registry::Changed,
    shell::{Model, Project, Shell},
    tab_errors::{self, LIMIT, TabError},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// model returns the model of the window main that shows the project p, whose space s1 holds the card main with the view tabs
/// tab-aaaaaa and tab-bbbbbb of notes, tab-aaaaaa active.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab = |id: &str| json!({"id": id, "plugin": "notes", "title": format!("tab {id}"), "origin": {"directory": null}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "main", "data": {
                    "activeId": "tab-aaaaaa",
                    "tabs": [tab("tab-aaaaaa"), tab("tab-bbbbbb")],
                }}},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws a frame.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext, Record) {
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
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            _ => Ok(Value::Null),
        }
    });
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

/// errors returns the `error` of each tab of the card main in `core.grid`, keyed by the tab.
fn errors(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Map<String, Value> {
    let changed: Changed = Rc::new(|_, _| {});
    let grid = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.grid"}), &changed)
            })
        })
        .unwrap_or_else(|refusal| panic!("the status core.grid: {refusal:?}"));
    grid["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .find(|card| card["id"] == "main")
        .expect("the card main")["tabs"]
        .as_array()
        .expect("the tabs of the card main")
        .iter()
        .map(|tab| {
            (
                tab["tab"]
                    .as_str()
                    .expect("the tab of a tab entry")
                    .to_string(),
                tab["error"].clone(),
            )
        })
        .collect()
}

/// view_call sends the view call `tab.error` with params from the view of the surface surface of generation 2 and returns the
/// result or the error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    surface: &str,
    id: u64,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": surface, "plugin": "notes", "generation": 2, "id": id, "command": "tab.error", "params": params});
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

#[test]
fn a_view_sets_and_removes_the_error_of_its_tab_until_the_tab_closes() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model());
    let none = |tabs: &[&str]| -> Map<String, Value> {
        tabs.iter()
            .map(|tab| (tab.to_string(), Value::Null))
            .collect()
    };
    assert_eq!(errors(&shell, cx), none(&["tab-aaaaaa", "tab-bbbbbb"]));
    let text = "저장하지 못했습니다 · notes.save: disk full";
    assert_eq!(
        view_call(&shell, cx, &record, "tab-bbbbbb", 1, json!(text)),
        Ok(Value::Null)
    );
    let mut shown = none(&["tab-aaaaaa"]);
    shown.insert("tab-bbbbbb".into(), json!(text));
    assert_eq!(errors(&shell, cx), shown);
    let longest = "e".repeat(LIMIT);
    let refused = [
        json!(""),
        json!("line\nbreak"),
        json!("next\u{85}line"),
        json!(format!("{longest}e")),
        json!(1),
        json!({"text": "x"}),
    ];
    for (id, params) in (2..).zip(refused) {
        assert_eq!(
            view_call(&shell, cx, &record, "tab-bbbbbb", id, params.clone()),
            Err(format!(
                "view call tab.error requires a text of 1 to 1024 characters without control characters or null, not {params}"
            ))
        );
    }
    // A refused call keeps the error that the tab shows.
    assert_eq!(errors(&shell, cx), shown);
    assert_eq!(
        view_call(&shell, cx, &record, "tab-bbbbbb", 10, json!(longest)),
        Ok(Value::Null)
    );
    shown.insert("tab-bbbbbb".into(), json!(longest));
    assert_eq!(errors(&shell, cx), shown);
    assert_eq!(
        view_call(&shell, cx, &record, "tab-bbbbbb", 11, Value::Null),
        Ok(Value::Null)
    );
    assert_eq!(errors(&shell, cx), none(&["tab-aaaaaa", "tab-bbbbbb"]));
    // The close of the tab withdraws its error, so a tab of the same identifier shows none.
    assert_eq!(
        view_call(&shell, cx, &record, "tab-aaaaaa", 12, json!("failed")),
        Ok(Value::Null)
    );
    let error = cx.update(|_, cx| shell.read(cx).model().tab_error("tab-aaaaaa").cloned());
    assert_eq!(
        error,
        Some(TabError {
            text: "failed".into(),
            cause: None
        })
    );
    let closed = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.tab.close", &json!({"tab": "tab-aaaaaa"}), cx)
        })
    });
    assert!(closed.is_ok(), "core.tab.close: {closed:?}");
    settle(cx);
    let error = cx.update(|_, cx| shell.read(cx).model().tab_error("tab-aaaaaa").cloned());
    assert_eq!(error, None);
    assert_eq!(errors(&shell, cx), none(&["tab-bbbbbb"]));
}

#[test]
fn a_refused_save_names_the_command_and_keeps_the_cause_that_the_text_cuts() {
    assert_eq!(
        tab_errors::save_failed("notes.save", "disk full\nretry"),
        TabError {
            text: "저장하지 못했습니다 · notes.save: disk full retry".into(),
            cause: None
        }
    );
    let prefix = "저장하지 못했습니다 · notes.save: ";
    let fits = "c".repeat(LIMIT - prefix.chars().count());
    assert_eq!(
        tab_errors::save_failed("notes.save", &fits),
        TabError {
            text: format!("{prefix}{fits}"),
            cause: None
        }
    );
    let cause = format!("{fits}가나다");
    let cut = tab_errors::save_failed("notes.save", &cause);
    assert_eq!(cut.text.chars().count(), LIMIT);
    assert_eq!(
        cut.text,
        format!("{prefix}{}…", "c".repeat(fits.chars().count() - 1))
    );
    assert_eq!(cut.cause, Some(cause));
}

/// records returns the place and the text of each `workbench.record.error` record that the model queued, in order.
fn records(model: &Model) -> Vec<(String, String)> {
    model
        .events
        .iter()
        .filter(|event| event.event == "workbench.record.error")
        .map(|event| {
            let text = |name: &str| event.fields[name].as_str().unwrap_or_default().to_string();
            (text("where"), text("text"))
        })
        .collect()
}

/// The error of a tab writes its record `tab error <tab>` when its text appears or changes, and a set with the same error writes
/// none, so two tabs whose errors are shown again at each change write one record each
/// ([notices](../../../docs/spec/notifications.md#notices), F2067).
#[test]
fn a_tab_error_writes_its_record_once_per_text() {
    let mut model = model();
    model.events.clear();
    let failed = |session: &str| TabError {
        text: format!("terminal mount failed: attach {session}: session {session} is not open"),
        cause: None,
    };
    let (first, second) = (failed("owned-a"), failed("owned-b"));
    for _ in 0..3 {
        model.set_tab_error("tab-aaaaaa", Some(first.clone()));
        model.set_tab_error("tab-bbbbbb", Some(second.clone()));
    }
    assert_eq!(
        records(&model),
        vec![
            ("tab error tab-aaaaaa".to_string(), first.text.clone()),
            ("tab error tab-bbbbbb".to_string(), second.text.clone()),
        ],
        "each tab writes one record for its text"
    );

    // A new text is a change, and an error that was removed appears again.
    let changed = failed("owned-c");
    model.set_tab_error("tab-aaaaaa", Some(changed.clone()));
    model.set_tab_error("tab-bbbbbb", None);
    model.set_tab_error("tab-bbbbbb", Some(second.clone()));
    // A cut save text carries its full cause after the text, as mygo writes it.
    let cause = "c".repeat(LIMIT + 10);
    let saved = tab_errors::save_failed("notes.save", &cause);
    model.set_tab_error("tab-aaaaaa", Some(saved.clone()));
    model.set_tab_error("tab-aaaaaa", Some(saved.clone()));
    assert_eq!(
        records(&model)[2..],
        [
            ("tab error tab-aaaaaa".to_string(), changed.text.clone()),
            ("tab error tab-bbbbbb".to_string(), second.text.clone()),
            ("tab error tab-aaaaaa".to_string(), format!("{}; full cause: {cause}", saved.text)),
        ],
        "a change and a new appearance write one record each"
    );
}
