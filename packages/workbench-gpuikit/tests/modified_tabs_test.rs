//! The questions of the modified tabs before a removal ([tab reports](../../../docs/spec/plugins.md#tab-reports)): the window asks one
//! modified tab at a time, those of the shown space first, and shows the project and the space of each tab before its question;
//! Close without saving goes on to the next tab and the removal runs after the last one, and Do not close and closing the layer end the
//! removal with every tab kept ([settings](../../../docs/spec/projects.md#settings)).

use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    modified_settle,
    modified_tabs::Settle,
    registry::Changed,
    shell::{Model, Project, Shell},
    tab_errors::{self, TabError},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// card returns the stored card node id with a tab of notes for each of tabs, the first active.
fn card(id: &str, tabs: &[&str]) -> Value {
    json!({
        "card": id,
        "data": {
            "activeId": tabs[0],
            "tabs": tabs
                .iter()
                .map(|tab| json!({"id": tab, "plugin": "notes", "title": format!("tab {tab}"), "origin": {"directory": null}}))
                .collect::<Vec<Value>>(),
        },
    })
}

/// layout_of is the stored layout of the one card root.
fn layout_of(root: Value) -> Value {
    let leader = root["card"].clone();
    json!({"state": {"root": root}, "leader": leader, "lastCard": 1, "focusedId": leader})
}

/// project returns the project id whose active space s1 holds the card main with the tabs first, and whose space s2 holds the card
/// far with the tabs second.
fn project(id: &str, first: &[&str], second: &[&str]) -> Project {
    Project {
        id: id.into(),
        title: format!("project {id}"),
        root: format!("/projects/{id}"),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "identity": "1:1",
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": layout_of(card("main", first))},
                {"id": "s2", "title": "space 2", "layout": layout_of(card("far", second))},
            ],
        }),
    }
}

/// model returns the model of the window main that holds the projects as project tabs and shows the first, with the tabs modified
/// reported as modified.
fn model(projects: Vec<Project>, modified: &[&str]) -> Model {
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}});
    model_of(notes, projects, modified)
}

/// saving_model returns the model of [model] whose plugin notes declares the save command `notes.save` with `surface.save`.
fn saving_model(projects: Vec<Project>, modified: &[&str]) -> Model {
    let notes = json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}, "save": "notes.save"},
        "exposes": {"commands": [{"name": "notes.save", "params": {}}]}});
    model_of(notes, projects, modified)
}

/// model_of returns the model of [model] with the plugin of the manifest notes.
fn model_of(notes: Value, projects: Vec<Project>, modified: &[&str]) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [notes];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.open = projects.iter().map(|project| project.id.clone()).collect();
    model.shown = Some(projects[0].id.clone());
    model.projects = projects;
    for tab in modified {
        model.set_modified(tab, true);
    }
    model
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws a frame.
/// The host owns each open project in this window, answers the folder of each stored root with the stored identity, allows each
/// removal that it asks, and answers every other call with null.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    open_forwarding(app, model, Value::Null)
}

/// open_forwarding opens the window of [open], whose host answers each call `exposureForward` with forward.
fn open_forwarding(
    app: &mut TestAppContext,
    model: Model,
    forward: Value,
) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
            "projectOpen" => Ok(json!({"local": true, "staged": false})),
            "projectRemoveAsk" => Ok(json!(true)),
            "exposureForward" => Ok(forward.clone()),
            _ => Ok(Value::Null),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle(cx);
    (shell, cx, record)
}

/// settle draws frames until the questions and the calls of the window have run: a pick shows the next space in one frame and asks
/// at its tab after the frame that draws it.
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

/// run runs command with params as a press of the window does and draws the frames that follow it.
fn run(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    let answered =
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
    if let Err(error) = answered {
        panic!("{command} {params}: {error}");
    }
    settle(cx);
}

/// question returns the open state and the title of the selection layer of the window, which `core.picker` reports.
fn question(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, Value) {
    let changed: Changed = Rc::new(|_, _| {});
    let picker = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.picker"}), &changed)
            })
        })
        .expect("the status core.picker");
    (picker["open"] == true, picker["title"].clone())
}

/// asked returns the title of the question of the tab id.
fn asked(id: &str) -> (bool, Value) {
    (
        true,
        json!(format!("tab {id} 탭에 저장하지 않은 변경이 있습니다")),
    )
}

/// shown returns the shown project and its active space.
fn shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (String, String) {
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        let project = model.opened().expect("the shown project");
        (
            project.id.clone(),
            project.record["activeSpaceId"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    })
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

/// projects returns the ids of the projects of the window.
fn projects(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .projects
            .iter()
            .map(|project| project.id.clone())
            .collect()
    })
}

#[test]
fn a_removal_asks_each_modified_tab_in_its_space_and_removes_the_project_after_the_last() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, record) = open(
        &mut app,
        model(projects_held, &["tab-bbbbbb", "tab-ffffff"]),
    );
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    assert_eq!(shown(&shell, cx), ("p".into(), "s1".into()));
    assert!(called(&record, "projectRemoveAsk").is_empty());
    // Close without saving shows the space of the next modified tab and asks at that tab.
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(question(&shell, cx), asked("tab-ffffff"));
    assert_eq!(shown(&shell, cx), ("p".into(), "s2".into()));
    assert!(called(&record, "projectRemoveAsk").is_empty());
    // The answer about the last tab runs the removal.
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert!(!question(&shell, cx).0);
    assert_eq!(called(&record, "projectRemoveAsk"), [json!("p")]);
    assert_eq!(
        called(&record, "workspace").last(),
        Some(&json!({"kind": "remove", "id": "p"}))
    );
    assert!(projects(&shell, cx).is_empty());
}

#[test]
fn a_kept_tab_and_a_closed_layer_end_the_removal_and_keep_every_tab() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, record) = open(
        &mut app,
        model(projects_held, &["tab-bbbbbb", "tab-ffffff"]),
    );
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    // Do not close ends the removal: no other tab is asked and the project stays.
    run(&shell, cx, "core.picker.pick", json!({"index": 1}));
    assert!(!question(&shell, cx).0);
    assert_eq!(shown(&shell, cx), ("p".into(), "s1".into()));
    // Closing the layer ends it in the same way, also at a later tab of the sequence.
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(question(&shell, cx), asked("tab-ffffff"));
    run(&shell, cx, "core.picker.close", json!({}));
    assert!(!question(&shell, cx).0);
    assert!(called(&record, "projectRemoveAsk").is_empty());
    assert_eq!(projects(&shell, cx), ["p"]);
    let modified = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        ["tab-bbbbbb", "tab-ffffff"].map(|tab| model.is_modified(tab))
    });
    assert_eq!(modified, [true, true]);
}

#[test]
fn a_removal_of_a_project_tab_that_the_window_does_not_show_shows_it_for_its_questions() {
    let mut app = TestAppContext::single();
    let projects_held = vec![
        project("p", &["tab-aaaaaa"], &["tab-bbbbbb"]),
        project("q", &["tab-cccccc"], &["tab-dddddd"]),
    ];
    let (shell, cx, record) = open(&mut app, model(projects_held, &["tab-dddddd"]));
    run(&shell, cx, "core.home.remove", json!({"project": "q"}));
    assert_eq!(question(&shell, cx), asked("tab-dddddd"));
    assert_eq!(shown(&shell, cx), ("q".into(), "s2".into()));
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(called(&record, "projectRemoveAsk"), [json!("q")]);
    // The window showed the removed project, so it opens the project that it still holds.
    assert_eq!(projects(&shell, cx), ["p"]);
    assert_eq!(shown(&shell, cx), ("p".into(), "s1".into()));
}

#[test]
fn a_removal_that_another_window_asks_answers_after_the_questions() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, record) = open(&mut app, model(projects_held, &["tab-bbbbbb"]));
    let ask = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.remove_request(&json!("p"), cx)));
        settle(cx);
    };
    ask(&shell, cx);
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    assert!(called(&record, "projectRemoveAnswer").is_empty());
    run(&shell, cx, "core.picker.pick", json!({"index": 1}));
    ask(&shell, cx);
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(
        called(&record, "projectRemoveAnswer"),
        [
            json!({"id": "p", "allowed": false}),
            json!({"id": "p", "allowed": true}),
        ]
    );
}

#[test]
fn a_settle_of_a_space_asks_only_the_tabs_of_that_space() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, _) = open(&mut app, model(projects_held, &["tab-ffffff"]));
    let settle_space = |shell: &Entity<Shell>, cx: &mut VisualTestContext, space: &str| {
        let settled: Rc<Cell<Option<bool>>> = Rc::default();
        let into = settled.clone();
        let scope = Settle::Space {
            project: "p".into(),
            space: space.into(),
        };
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.settle_modified(scope, move |_, settled, _| into.set(Some(settled)), cx)
            })
        });
        settled
    };
    // The shown space s1 holds no modified tab, so its settle ends at once without a question.
    let settled = settle_space(&shell, cx, "s1");
    assert_eq!(settled.get(), Some(true));
    settle(cx);
    assert!(!question(&shell, cx).0);
    // The space s2 holds one; its settle shows s2, asks and ends with the answer.
    let settled = settle_space(&shell, cx, "s2");
    settle(cx);
    assert_eq!(question(&shell, cx), asked("tab-ffffff"));
    assert_eq!(shown(&shell, cx), ("p".into(), "s2".into()));
    assert_eq!(settled.get(), None);
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(settled.get(), Some(true));
    assert!(!question(&shell, cx).0);
}

/// request sends the exposure request `command.run` id of command with params to the window, draws the frames that follow it, and
/// returns the reply that the window sent for it through `exposureReply`, or None while the request waits.
fn request(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    id: u64,
    command: &str,
    params: Value,
) -> Option<Value> {
    let request = json!({"id": id, "method": "command.run", "params": {"name": command, "params": params, "caller": {"kind": "outside"}}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    settle(cx);
    reply(record, id)
}

/// reply returns the reply that the window sent for the request id through `exposureReply`, or None.
fn reply(record: &Record, id: u64) -> Option<Value> {
    called(record, "exposureReply")
        .into_iter()
        .find_map(|sent| {
            let reply: Value = serde_json::from_str(sent.as_str()?).ok()?;
            (reply["id"] == json!(id)).then_some(reply)
        })
}

/// `core.project.close {id}` asks about each modified tab of the project and answers after the questions: closed false when a tab
/// is kept, and closed true after the removal ([settings](../../../docs/spec/projects.md#settings)).
#[test]
fn a_project_close_answers_whether_the_project_closed_after_the_questions() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, record) = open(&mut app, model(projects_held, &["tab-bbbbbb"]));
    let close = json!({"id": "p"});
    assert_eq!(
        request(&shell, cx, &record, 7, "core.project.close", close.clone()),
        None
    );
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    run(&shell, cx, "core.picker.pick", json!({"index": 1}));
    assert_eq!(
        reply(&record, 7),
        Some(json!({"id": 7, "result": {"closed": false}}))
    );
    assert_eq!(projects(&shell, cx), ["p"]);
    assert_eq!(
        request(&shell, cx, &record, 8, "core.project.close", close),
        None
    );
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(
        reply(&record, 8),
        Some(json!({"id": 8, "result": {"closed": true}}))
    );
    assert!(projects(&shell, cx).is_empty());
    assert_eq!(called(&record, "projectRemoveAsk"), [json!("p")]);
}

/// spaces returns the ids of the spaces of the project id and its active space.
fn spaces(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> (Vec<String>, String) {
    cx.update(|_, cx| {
        let model = shell.read(cx).model();
        let project = model.project(id).expect("the project");
        let ids = project.record["spaces"]
            .as_array()
            .expect("the spaces")
            .iter()
            .map(|space| space["id"].as_str().unwrap_or_default().to_string())
            .collect();
        let active = project.record["activeSpaceId"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        (ids, active)
    })
}

/// `core.space.close {id}` asks about each modified tab of the space and answers after the questions: closed false when a tab is
/// kept, and closed true after the space closed, whose next space becomes active and whose layout the window writes; the last
/// space does not close.
#[test]
fn a_space_close_answers_whether_the_space_closed_after_the_questions() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, record) = open(&mut app, model(projects_held, &["tab-bbbbbb"]));
    let close = json!({"id": "s1"});
    assert_eq!(
        request(&shell, cx, &record, 7, "core.space.close", close.clone()),
        None
    );
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    run(&shell, cx, "core.picker.pick", json!({"index": 1}));
    assert_eq!(
        reply(&record, 7),
        Some(json!({"id": 7, "result": {"closed": false}}))
    );
    assert_eq!(
        spaces(&shell, cx, "p"),
        (vec!["s1".into(), "s2".into()], "s1".into())
    );
    assert_eq!(
        request(&shell, cx, &record, 8, "core.space.close", close),
        None
    );
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(
        reply(&record, 8),
        Some(json!({"id": 8, "result": {"closed": true}}))
    );
    assert_eq!(spaces(&shell, cx, "p"), (vec!["s2".into()], "s2".into()));
    let written = called(&record, "workspace");
    let last = written.last().expect("the layout write");
    assert_eq!(last["kind"], "patch");
    assert_eq!(last["patch"]["activeSpaceId"], "s2");
    assert_eq!(last["patch"]["spaces"].as_array().map(Vec::len), Some(1));
    assert!(cx.update(|_, cx| !shell.read(cx).model().is_modified("tab-bbbbbb")));
    // The last space does not close, and asks nothing.
    assert_eq!(
        request(
            &shell,
            cx,
            &record,
            9,
            "core.space.close",
            json!({"id": "s2"})
        ),
        Some(json!({"id": 9, "result": {"closed": false}}))
    );
    assert!(!question(&shell, cx).0);
    assert_eq!(spaces(&shell, cx, "p"), (vec!["s2".into()], "s2".into()));
}

/// An open in the opening mode `replace` asks about each modified tab of the shown project before the project leaves the window: a
/// kept tab keeps the shown project and opens nothing, and after the questions the open releases the shown project
/// ([settings](../../../docs/spec/projects.md#settings)).
#[test]
fn an_open_in_the_replace_mode_asks_the_modified_tabs_of_the_shown_project_first() {
    let mut app = TestAppContext::single();
    let projects_held = vec![
        project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"]),
        project("q", &["tab-cccccc"], &["tab-dddddd"]),
    ];
    let mut held = model(projects_held, &["tab-bbbbbb"]);
    held.open = vec!["p".into()];
    held.common
        .insert("projectOpening".into(), json!("replace"));
    let (shell, cx, record) = open(&mut app, held);
    run(&shell, cx, "core.project.activate", json!({"id": "q"}));
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    assert!(called(&record, "projectOpen").is_empty());
    run(&shell, cx, "core.picker.pick", json!({"index": 1}));
    assert!(!question(&shell, cx).0);
    assert!(called(&record, "projectOpen").is_empty());
    assert_eq!(shown(&shell, cx), ("p".into(), "s1".into()));
    run(&shell, cx, "core.project.activate", json!({"id": "q"}));
    run(&shell, cx, "core.picker.pick", json!({"index": 0}));
    assert_eq!(called(&record, "projectOpen").len(), 1);
    assert_eq!(called(&record, "projectRelease"), [json!("p")]);
    assert_eq!(shown(&shell, cx), ("q".into(), "s1".into()));
}

/// SAVE_ANSWERS are the names of the answers of the question of a modified tab whose plugin declares `surface.save`.
const SAVE_ANSWERS: [&str; 3] = ["저장하고 닫기", "저장하지 않고 닫기", "닫지 않기"];

/// answers returns the names of the items of the open selection layer of the window.
fn answers(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    let changed: Changed = Rc::new(|_, _| {});
    let picker = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.picker"}), &changed)
            })
        })
        .expect("the status core.picker");
    picker["items"]
        .as_array()
        .expect("the items of core.picker")
        .iter()
        .map(|item| {
            item["name"]
                .as_str()
                .expect("the name of an item")
                .to_string()
        })
        .collect()
}

/// held returns the tabs of the card main of the shown space, which `core.grid` reports.
fn held(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    let changed: Changed = Rc::new(|_, _| {});
    let grid = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status("status.get", &json!({"name": "core.grid"}), &changed)
            })
        })
        .expect("the status core.grid");
    grid["cards"]
        .as_array()
        .expect("the cards of core.grid")
        .iter()
        .find(|card| card["id"] == "main")
        .map(|card| {
            card["tabs"]
                .as_array()
                .expect("the tabs of the card main")
                .iter()
                .map(|tab| {
                    tab["tab"]
                        .as_str()
                        .expect("the tab of a tab entry")
                        .to_string()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// save_answer picks 저장하고 닫기, the first answer, and, when clean, reports the tab tab clean through `tab.modified` false before the
/// save command answers, as a view whose save succeeds does; then it draws the frames that follow.
fn save_answer(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: &str, clean: bool) {
    let picked = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.picker.pick", &json!({"index": 0}), cx)
        })
    });
    if let Err(error) = picked {
        panic!("core.picker.pick: {error}");
    }
    if clean {
        let call = json!({"surface": tab, "plugin": "notes", "generation": 2, "id": 1, "command": "tab.modified", "params": false});
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
    }
    settle(cx);
}

/// saved returns the save command run that the window forwarded to the view of tab.
fn saved(tab: &str) -> Value {
    json!({"surface": tab, "method": "command.run", "params": {"name": "notes.save", "params": {}, "caller": {"kind": "core"}}})
}

/// The question of a modified tab whose plugin declares `surface.save` offers 저장하고 닫기 first; it runs the save command on the
/// surface of the tab and closes the tab when the command succeeds and the tab is no longer modified
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn save_and_close_runs_the_save_command_and_closes_the_tab_it_saved() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, record) = open_forwarding(
        &mut app,
        saving_model(projects_held, &["tab-bbbbbb"]),
        json!({"result": null}),
    );
    run(&shell, cx, "core.tab.close", json!({"tab": "tab-bbbbbb"}));
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    assert_eq!(answers(&shell, cx), SAVE_ANSWERS);
    save_answer(&shell, cx, "tab-bbbbbb", true);
    assert_eq!(called(&record, "exposureForward"), [saved("tab-bbbbbb")]);
    assert!(!question(&shell, cx).0);
    assert_eq!(held(&shell, cx), ["tab-aaaaaa"]);
    let error = cx.update(|_, cx| shell.read(cx).model().tab_error("tab-bbbbbb").cloned());
    assert_eq!(error, None);
}

/// A save that the surface refuses shows `저장하지 못했습니다 · <command>: <error>` as the error of the tab and keeps the tab, and a save
/// that succeeds but leaves the tab modified shows the text of `unsaved_text` and keeps it too
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_refused_save_and_a_save_that_leaves_the_tab_modified_keep_the_tab_with_its_error() {
    let refusals = [
        (
            json!({"error": {"code": 1, "message": "disk full"}}),
            tab_errors::save_failed("notes.save", "disk full"),
        ),
        (
            json!({"result": null}),
            TabError {
                text: modified_settle::unsaved_text("notes.save", "tab"),
                cause: None,
            },
        ),
    ];
    for (forward, refusal) in refusals {
        let mut app = TestAppContext::single();
        let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
        let (shell, cx, record) = open_forwarding(
            &mut app,
            saving_model(projects_held, &["tab-bbbbbb"]),
            forward,
        );
        run(&shell, cx, "core.tab.close", json!({"tab": "tab-bbbbbb"}));
        assert_eq!(answers(&shell, cx), SAVE_ANSWERS);
        save_answer(&shell, cx, "tab-bbbbbb", false);
        assert_eq!(called(&record, "exposureForward"), [saved("tab-bbbbbb")]);
        assert!(!question(&shell, cx).0);
        assert_eq!(held(&shell, cx), ["tab-aaaaaa", "tab-bbbbbb"]);
        let error = cx.update(|_, cx| shell.read(cx).model().tab_error("tab-bbbbbb").cloned());
        assert_eq!(error, Some(refusal));
    }
}

/// In the questions of a removal, a save that leaves the tab unmodified goes on to the next question as Close without saving does,
/// and a refused save ends the removal with every tab kept ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_save_in_the_questions_of_a_removal_goes_on_and_a_refused_save_ends_the_removal() {
    let mut app = TestAppContext::single();
    let projects_held = vec![project("p", &["tab-aaaaaa", "tab-bbbbbb"], &["tab-ffffff"])];
    let (shell, cx, record) = open_forwarding(
        &mut app,
        saving_model(projects_held, &["tab-bbbbbb", "tab-ffffff"]),
        json!({"result": null}),
    );
    run(&shell, cx, "core.home.remove", json!({"project": "p"}));
    assert_eq!(question(&shell, cx), asked("tab-bbbbbb"));
    assert_eq!(answers(&shell, cx), SAVE_ANSWERS);
    save_answer(&shell, cx, "tab-bbbbbb", true);
    assert_eq!(question(&shell, cx), asked("tab-ffffff"));
    assert!(called(&record, "projectRemoveAsk").is_empty());
    // The save of tab-ffffff leaves it modified, so the removal ends and the project stays.
    save_answer(&shell, cx, "tab-ffffff", false);
    assert!(!question(&shell, cx).0);
    assert!(called(&record, "projectRemoveAsk").is_empty());
    assert_eq!(projects(&shell, cx), ["p"]);
    let error = cx.update(|_, cx| shell.read(cx).model().tab_error("tab-ffffff").cloned());
    assert_eq!(
        error.map(|error| error.text),
        Some(modified_settle::unsaved_text("notes.save", "tab"))
    );
}
