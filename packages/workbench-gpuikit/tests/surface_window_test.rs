//! The request `surface.window {surface}` that the host sends to each ready window answers the space whose layout holds the tab
//! surface among the spaces of the projects that the window opened, the shown space from its current layout and each other space from
//! its stored layout ([methods](../../../docs/spec/exposure.md#methods)). The page and the workbench of the mygo host run the same case
//! ([workbench cases](../../../docs/spec/host-contract.md#workbench-cases)).

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// layout_of is the stored layout of one card id that holds a tab of notes for each of tabs.
fn layout_of(id: &str, tabs: &[&str]) -> Value {
    json!({
        "state": {"root": {"card": id, "data": {
            "activeId": tabs[0],
            "tabs": tabs.iter().map(|tab| json!({"id": tab, "plugin": "notes", "title": tab})).collect::<Vec<Value>>(),
        }}},
        "leader": id,
        "lastCard": 1,
        "focusedId": null,
    })
}

/// project is the project id whose spaces s1, the active one, and s2 hold the tabs first and second.
fn project(id: &str, first: &str, second: &str) -> Project {
    Project {
        id: id.into(),
        title: format!("project {id}"),
        root: format!("/projects/{id}"),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": layout_of(&format!("{id}-a"), &[first])},
                {"id": "s2", "title": "space 2", "layout": layout_of(&format!("{id}-b"), &[second])},
            ],
        }),
    }
}

/// open opens a window that shows the project p of the projects p and q, of which only p is open in the window, and returns the
/// shell, its context and the replies that the window sent to the host.
fn open(
    app: &mut TestAppContext,
) -> (
    Entity<Shell>,
    &mut VisualTestContext,
    Arc<Mutex<Vec<Value>>>,
) {
    app.update(gpui_kit::init);
    let manifests = vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": r#"<path d="M2 2h12"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = vec![
        project("p", "tab-p1", "tab-p2"),
        project("q", "tab-q1", "tab-q2"),
    ];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    let replies = Arc::new(Mutex::new(Vec::new()));
    let sent = replies.clone();
    let calls: Calls = Arc::new(move |name, argument| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "exposureReply" => {
            let text = argument.as_str().expect("the text of the reply");
            sent.lock()
                .expect("the replies")
                .push(serde_json::from_str(text).expect("the reply"));
            Ok(Value::Null)
        }
        _ => Ok(Value::Null),
    });
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, cx, replies)
}

/// ask sends the request `surface.window` with params to the window and returns the reply of the window.
fn ask(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    replies: &Arc<Mutex<Vec<Value>>>,
    params: Value,
) -> Value {
    let request = json!({"id": 7, "method": "surface.window", "params": params});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    cx.run_until_parked();
    let mut replies = replies.lock().expect("the replies");
    assert_eq!(replies.len(), 1, "the window answers the request once");
    replies.remove(0)
}

// contract: layout.surface-window.answers-the-space
#[test]
fn the_window_answers_the_space_whose_layout_holds_the_tab() {
    let mut app = TestAppContext::single();
    let (shell, cx, replies) = open(&mut app);
    let mut ask = |params: Value| ask(&shell, cx, &replies, params);
    assert_eq!(
        ask(json!({"surface": "tab-p1"})),
        json!({"id": 7, "result": {"space": "s1"}})
    );
    assert_eq!(
        ask(json!({"surface": "tab-p2"})),
        json!({"id": 7, "result": {"space": "s2"}})
    );
    // A tab of a project that the window did not open, and a tab of no space, are in no layout of the window.
    assert_eq!(
        ask(json!({"surface": "tab-q1"})),
        json!({"id": 7, "result": null})
    );
    assert_eq!(
        ask(json!({"surface": "tab-none"})),
        json!({"id": 7, "result": null})
    );
    let refused = json!({"id": 7, "error": {"code": -32602, "message": "surface must be a non-empty string"}});
    for params in [
        json!({}),
        json!({"surface": ""}),
        json!({"surface": 3}),
        Value::Null,
    ] {
        assert_eq!(ask(params.clone()), refused, "the params {params}");
    }
}
