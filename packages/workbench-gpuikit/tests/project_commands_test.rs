//! The project commands of an endpoint client ([projects](../../../docs/spec/projects.md)): `core.project.open` registers a folder
//! as a project with a fresh layout, opens it and answers the stored project, `core.project.move` moves a project in the saved order
//! and `core.project.pin` pins or unpins it, through the host call `workspace`, as page and mygo run them.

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
};

/// Host is the host of a test window: the stored projects, its calls `workspace` in order with their arguments, and the replies of
/// the window to its requests.
#[derive(Default)]
struct Host {
    projects: Vec<Value>,
    workspace: Vec<Value>,
    replies: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// record returns the stored record of the project id.
fn record(id: &str) -> Value {
    let layout = json!({"state": {"root": {"card": "main", "data": {"activeId": format!("{id}-tab"), "tabs": [
        {"id": format!("{id}-tab"), "plugin": "plain", "title": "Plain"},
    ]}}}, "leader": "main", "lastCard": 1, "focusedId": "main"});
    json!({"id": id, "root": format!("/projects/{id}"), "identity": format!("identity of {id}"), "title": format!("project {id}"),
           "color": "#5b8def", "named": 1, "spaces": [{"id": format!("{id}-space"), "title": "SPACE1", "layout": layout}],
           "activeSpaceId": format!("{id}-space"), "settings": {}})
}

/// answer answers the call name of the window with argument from host: a folder with its root and an identity, a workspace add that
/// stores the project without its settings and answers it, as the host library does, a snapshot of the stored projects with their
/// settings, a move and a patch of the stored projects, and an open in this window.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().map_err(|error| error.to_string())?;
    match (name, argument["kind"].as_str()) {
        ("exposureReply", _) => {
            let text = argument.as_str().ok_or("the reply is no text")?;
            let reply = serde_json::from_str(text).map_err(|error| error.to_string())?;
            host.replies.push(reply);
            Ok(Value::Null)
        }
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        ("appearance", _) => Ok(json!({"mode": "dark"})),
        ("appUpdateState", _) => Ok(json!({"version": "1.0.0", "available": null})),
        ("projectFolder", _) => {
            let root = argument.as_str().ok_or("the root is no text")?;
            Ok(json!({"root": root, "identity": format!("identity of {root}")}))
        }
        ("projectOpen", _) => Ok(json!({"local": true, "staged": true})),
        ("workspace", kind) => {
            host.workspace.push(argument.clone());
            let at = host
                .projects
                .iter()
                .position(|project| project["id"] == argument["id"]);
            match kind {
                Some("add") => {
                    let mut project = argument["project"].clone();
                    project
                        .as_object_mut()
                        .ok_or("the project is no object")?
                        .remove("settings");
                    host.projects.push(project.clone());
                    Ok(project)
                }
                Some("snapshot") => {
                    let projects: Vec<Value> = host
                        .projects
                        .iter()
                        .map(|project| {
                            let mut project = project.clone();
                            project["settings"] = json!({});
                            project
                        })
                        .collect();
                    Ok(json!({"projects": projects, "common": {}}))
                }
                Some("move") => {
                    let delta = argument["delta"]
                        .as_i64()
                        .ok_or("the delta is no integer")?;
                    if let Some(at) = at {
                        let to = at as i64 + delta;
                        if (0..host.projects.len() as i64).contains(&to) {
                            let project = host.projects.remove(at);
                            host.projects.insert(to as usize, project);
                        }
                    }
                    Ok(Value::Null)
                }
                Some("patch") => {
                    if let Some(at) = at {
                        for (key, value) in argument["patch"]
                            .as_object()
                            .ok_or("the patch is no object")?
                        {
                            host.projects[at][key] = value.clone();
                        }
                    }
                    Ok(json!(at.is_some()))
                }
                _ => Ok(Value::Null),
            }
        }
        _ => Ok(Value::Null),
    }
}

/// open opens a window of 1200 by 800 whose host is host and whose model holds the stored projects of host, and returns its shell;
/// host then forgets the calls `workspace` of the start of the window.
fn open(app: &mut TestAppContext, host: Shared) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = vec![
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = host
        .lock()
        .expect("the host")
        .projects
        .iter()
        .map(|record| Project {
            id: record["id"].as_str().expect("the id").into(),
            title: record["title"].as_str().expect("the title").into(),
            root: record["root"].as_str().expect("the root").into(),
            pinned: false,
            settings: Map::new(),
            record: record.clone(),
        })
        .collect();
    let kept = host.clone();
    let calls: Calls = Arc::new(move |name, argument| answer(&host, name, argument));
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    kept.lock().expect("the host").workspace.clear();
    (shell, cx)
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// request runs command with params as the request `command.run` id of the core caller, draws the window until it answered and
/// returns the reply of the window.
fn request(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Shared,
    id: u64,
    command: &str,
    params: Value,
) -> Value {
    let request = json!({"id": id, "method": "command.run", "params": {
        "name": command, "params": params, "caller": {"kind": "core"}}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    for _ in 0..3 {
        redraw(cx);
    }
    let host = host.lock().expect("the host");
    host.replies
        .iter()
        .find(|reply| reply["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no reply {id} in {:?}", host.replies))
}

/// status reads the status name.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
}

/// ids returns the ids of the projects of `core.projects` in their order.
fn ids(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    status(shell, cx, "core.projects")
        .as_array()
        .expect("the projects")
        .iter()
        .map(|project| project["id"].as_str().expect("the id").to_string())
        .collect()
}

/// host returns a host that stores the projects ids.
fn host(ids: &[&str]) -> Shared {
    Arc::new(Mutex::new(Host {
        projects: ids.iter().map(|id| record(id)).collect(),
        ..Host::default()
    }))
}

/// `core.project.open {root, color}` stores the folder of root as a project of the color, `#ffb36b` without one, whose one space
/// SPACE1 holds a fresh layout, shows it, and answers the project that the host stored; an empty root is refused with `Project
/// directory is empty`.
#[test]
fn the_open_of_a_root_stores_the_project_shows_it_and_answers_it() {
    let mut app = TestAppContext::single();
    let host = host(&["p"]);
    let (shell, cx) = open(&mut app, host.clone());
    let reply = request(
        &shell,
        cx,
        &host,
        1,
        "core.project.open",
        json!({"root": "/work/new"}),
    );
    let stored = &reply["result"];
    assert_eq!(stored["root"], "/work/new", "{reply}");
    assert_eq!(stored["identity"], "identity of /work/new");
    assert_eq!(stored["title"], "new");
    assert_eq!(stored["color"], "#ffb36b");
    assert_eq!(stored["named"], 1);
    assert_eq!(stored["spaces"][0]["title"], "SPACE1");
    assert_eq!(stored["activeSpaceId"], stored["spaces"][0]["id"]);
    assert_eq!(stored.get("settings"), None, "the answer of the host add");
    assert_eq!(
        host.lock().expect("the host").projects[1]["id"],
        stored["id"]
    );
    assert_eq!(status(&shell, cx, "core.project")["id"], stored["id"]);
    let reply = request(
        &shell,
        cx,
        &host,
        2,
        "core.project.open",
        json!({"root": "/work/tinted", "color": "#123456"}),
    );
    assert_eq!(reply["result"]["color"], "#123456", "{reply}");
    let reply = request(
        &shell,
        cx,
        &host,
        3,
        "core.project.open",
        json!({"root": "  "}),
    );
    assert_eq!(
        reply["error"]["message"], "Project directory is empty",
        "{reply}"
    );
}

/// `core.project.move {id, delta}` moves the project in the saved order through `workspace move` and answers null; a move past
/// either end moves nothing.
#[test]
fn the_move_of_a_project_changes_the_saved_order() {
    let mut app = TestAppContext::single();
    let host = host(&["p", "q", "r"]);
    let (shell, cx) = open(&mut app, host.clone());
    let reply = request(
        &shell,
        cx,
        &host,
        1,
        "core.project.move",
        json!({"id": "r", "delta": -2}),
    );
    assert_eq!(reply, json!({"id": 1, "result": null}));
    assert_eq!(
        host.lock().expect("the host").workspace,
        [json!({"kind": "move", "id": "r", "delta": -2})]
    );
    assert_eq!(ids(&shell, cx), ["r", "p", "q"]);
    let reply = request(
        &shell,
        cx,
        &host,
        2,
        "core.project.move",
        json!({"id": "q", "delta": 1}),
    );
    assert_eq!(reply, json!({"id": 2, "result": null}));
    assert_eq!(ids(&shell, cx), ["r", "p", "q"], "a move past the end");
}

/// `core.project.pin {id, pinned}` stores the pin through `workspace patch` and answers null, and `core.projects` reports it.
#[test]
fn the_pin_of_a_project_stores_the_pin() {
    let mut app = TestAppContext::single();
    let host = host(&["p", "q"]);
    let (shell, cx) = open(&mut app, host.clone());
    let reply = request(
        &shell,
        cx,
        &host,
        1,
        "core.project.pin",
        json!({"id": "q", "pinned": true}),
    );
    assert_eq!(reply, json!({"id": 1, "result": null}));
    assert_eq!(
        host.lock().expect("the host").workspace,
        [json!({"kind": "patch", "id": "q", "patch": {"pinned": true}})]
    );
    assert_eq!(status(&shell, cx, "core.projects")[1]["pinned"], true);
    let reply = request(
        &shell,
        cx,
        &host,
        2,
        "core.project.pin",
        json!({"id": "q", "pinned": false}),
    );
    assert_eq!(reply, json!({"id": 2, "result": null}));
    assert_eq!(status(&shell, cx, "core.projects")[1]["pinned"], false);
}
