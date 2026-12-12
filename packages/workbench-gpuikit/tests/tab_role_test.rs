//! The role of a tab in a window of the GPUI test platform ([agent roles](../../../docs/spec/agent-roles.md#tab-role-state)): the
//! status `core.tab.role` of a surface holds the last role status that the host answered for the tab, which the first read of the tab
//! reads; `core.tab.role` assigns a role through `workspace {kind: rolePut}`, `core.tab.role.confirm` confirms the fingerprint on the
//! surface of its caller through `workspace {kind: roleConfirm}`, and `core.layout.open` gives the tab that it adds the role of its
//! start parameter role. A role that the host cannot assign is the answer of the command and the error of the tab
//! ([failures](../../../docs/spec/agent-roles.md#failures-of-a-role)).

#[path = "support/plugin_state.rs"]
mod plugin_state;

use std::{
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    shell::{Model, Project, Shell},
    tab_errors::TabError,
};

/// FINGERPRINT is the fingerprint of every role file of the test host.
const FINGERPRINT: &str = "0123456789abcdef";

/// model returns the model of a window that loaded term, whose tabs take the start parameter role, and shows the project p, whose
/// space s1 holds the card a with the term tabs a1, active, and a2.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "term", "title": "Term"}]},
    }}});
    let manifests = [json!({
        "id": "term", "name": "Term", "mark": "T", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {
            "composition": {"kind": "view", "page": "index.html"},
            "params": {"type": "object", "properties": {"role": {"type": ["string", "null"]}}},
        },
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let tab =
        |id: &str| json!({"id": id, "plugin": "term", "title": id, "origin": {"directory": null}});
    let card = json!({"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1"), tab("a2")]}});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "named": 1,
            "spaces": [
                {"id": "s1", "title": "space 1", "layout": {"state": {"root": card}, "leader": "a", "lastCard": 1, "focusedId": "a"}},
            ],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
        .tab_states
        .open(&json!({"format": 1, "tabs": {}}))
        .expect("the tab state store opens");
    model
}

/// Host is what the host of a test window holds and received: the role status of each tab, the error with which it refuses the next
/// role write, each workspace call as its kind with its tab, each reply of an exposure request and each changed value of a watch.
#[derive(Default)]
struct Host {
    roles: HashMap<String, Value>,
    seq: u64,
    refusal: Option<String>,
    calls: Vec<String>,
    replies: Vec<Value>,
    changes: Vec<Value>,
}

type Shared = Arc<Mutex<Host>>;

/// path returns the role file path of tab.
fn path(tab: &str) -> String {
    format!("/config/agents/{tab}/role.md")
}

/// no_role returns the role status of a tab without a role.
fn no_role() -> Value {
    json!({"role": null, "generation": null, "state": null, "seq": 0, "fingerprint": null, "path": null})
}

/// answer answers the host call name with argument for host: the role kinds of `workspace` as the host answers them, which defines the
/// role reviewer.
fn answer(host: &Shared, name: &str, argument: Value) -> Result<Value, String> {
    let mut host = host.lock().expect("the host");
    match name {
        "exposureReply" => {
            let text = argument.as_str().ok_or("the reply is no text")?;
            let reply = serde_json::from_str(text).map_err(|error| error.to_string())?;
            host.replies.push(reply);
            return Ok(Value::Null);
        }
        "exposureChanged" => {
            host.changes.push(argument);
            return Ok(Value::Null);
        }
        "appearance" => return Ok(json!({"mode": "dark"})),
        "appUpdateState" => return Ok(json!({"version": "1.0.0", "available": null})),
        "syncSurfaces" => return Ok(json!({"ticket": 1, "placements": []})),
        "workspace" if argument["kind"] == "tabFiles" => return Ok(json!([])),
        "workspace" => {}
        _ => return Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
    }
    // default: every workspace call of the window names its kind.
    let kind = argument["kind"].as_str().unwrap_or_default().to_string();
    // default: a kind without a tab names none.
    let tab = argument["tab"].as_str().unwrap_or_default().to_string();
    match kind.as_str() {
        "rolesStatus" => Ok(json!({"seq": 1, "roles": [
            {"id": "reviewer", "text": "Review", "ko": "검토", "files": []},
        ]})),
        "role" => {
            host.calls.push(format!("role {tab}"));
            Ok(host.roles.get(&tab).cloned().unwrap_or_else(no_role))
        }
        "rolePut" => {
            host.calls
                .push(format!("rolePut {tab} {}", argument["role"]));
            if let Some(refusal) = host.refusal.take() {
                return Err(refusal);
            }
            host.seq += 1;
            let status = match argument["role"].as_str() {
                Some(role) => {
                    json!({"role": role, "generation": 1, "state": "pending", "seq": host.seq,
                    "fingerprint": FINGERPRINT, "path": path(&tab)})
                }
                None => json!({"role": null, "generation": null, "state": null, "seq": host.seq,
                    "fingerprint": null, "path": null}),
            };
            host.roles.insert(tab, status.clone());
            Ok(status)
        }
        "roleConfirm" => {
            host.calls.push(format!("roleConfirm {tab}"));
            let Some(mut status) = host.roles.get(&tab).cloned() else {
                return Err(format!("surface \"{tab}\" has no tab"));
            };
            if argument["fingerprint"] != FINGERPRINT {
                return Err(format!(
                    "stale fingerprint: read the role file again at {}",
                    path(&tab)
                ));
            }
            host.seq += 1;
            status["state"] = json!("ready");
            status["seq"] = json!(host.seq);
            host.roles.insert(tab, status.clone());
            Ok(status)
        }
        "patch" => {
            host.calls.push("patch".to_string());
            Ok(Value::Null)
        }
        _ => Ok(Value::Null),
    }
}

/// Window is a window of the tests: its shell and its host.
struct Window<'a> {
    shell: Entity<Shell>,
    host: Shared,
    cx: &'a mut VisualTestContext,
}

/// open opens a window of 1200 by 800 whose shell shows the model of the tests, and draws a frame.
fn open(app: &mut TestAppContext) -> Window<'_> {
    open_model(app, model())
}

/// open_model opens a window of 1200 by 800 whose shell shows model, and draws a frame.
fn open_model(app: &mut TestAppContext, model: Model) -> Window<'_> {
    app.update(gpui_kit::init);
    let host: Shared = Arc::default();
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let host = host.clone();
        move |window, cx| {
            let calls = Arc::new(move |name: &str, argument: Value| answer(&host, name, argument));
            Shell::new(binder, model, calls, window, cx)
        }
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    Window { shell, host, cx }
}

/// redraw runs the pending work of the window, draws the next frame and runs the work that the frame started.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

impl Window<'_> {
    /// send sends the exposure request id with method and params, runs the window until it rests and returns the result or the code
    /// and the message of the error of its reply.
    fn send(&mut self, id: u64, method: &str, params: Value) -> Result<Value, (i64, String)> {
        let request = json!({"id": id, "method": method, "params": params});
        let shell = self.shell.clone();
        self.cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
        });
        redraw(self.cx);
        redraw(self.cx);
        let reply = self
            .host
            .lock()
            .expect("the host")
            .replies
            .iter()
            .find(|reply| reply["id"] == json!(id))
            .cloned()
            .unwrap_or_else(|| panic!("no reply to the request {id} {method}"));
        match reply.get("error") {
            Some(error) => Err((
                error["code"].as_i64().expect("a code"),
                error["message"].as_str().expect("a message").to_string(),
            )),
            None => Ok(reply["result"].clone()),
        }
    }

    /// request runs command with params for caller through the request command.run id.
    fn request(
        &mut self,
        id: u64,
        command: &str,
        params: Value,
        caller: Value,
    ) -> Result<Value, (i64, String)> {
        self.send(
            id,
            "command.run",
            json!({"name": command, "params": params, "caller": caller}),
        )
    }

    /// calls takes the role and layout calls that the host received since the last take.
    fn calls(&mut self) -> Vec<String> {
        std::mem::take(&mut self.host.lock().expect("the host").calls)
    }

    /// changes takes the changed values of watches that the host received since the last take.
    fn changes(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.host.lock().expect("the host").changes)
    }

    /// refuse makes the host refuse the next role write with error.
    fn refuse(&mut self, error: &str) {
        self.host.lock().expect("the host").refusal = Some(error.to_string());
    }

    /// error returns the error of the tab tab.
    fn error(&mut self, tab: &str) -> Option<TabError> {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.read(cx).model().tab_error(tab).cloned())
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
}

/// core returns the caller of a run of core.
fn core() -> Value {
    json!({"kind": "core"})
}

/// shown_error returns the error of a tab with the text text.
fn shown_error(text: &str) -> Option<TabError> {
    Some(TabError {
        text: text.to_string(),
        cause: None,
    })
}

/// The status `core.tab.role` of a surface is the null members until the host answered the first read of the tab, which reads the
/// stored record once, and then the record of the host; a read or a watch without a surface is refused before any read.
#[gpui_kit::test]
fn the_role_status_of_a_tab_is_the_stored_record_that_its_first_read_reads(
    app: &mut TestAppContext,
) {
    let mut window = open(app);
    window.host.lock().expect("the host").roles.insert(
        "a1".to_string(),
        json!({"role": "reviewer", "generation": 2, "state": "ready", "seq": 0, "fingerprint": FINGERPRINT, "path": path("a1")}),
    );
    window.calls();
    assert_eq!(
        window.send(1, "status.get", json!({"name": "core.tab.role"})),
        Err((
            -32602,
            "status.get for core.tab.role requires a surface".to_string()
        ))
    );
    assert_eq!(
        window.send(2, "status.watch", json!({"name": "core.tab.role"})),
        Err((
            -32602,
            "status.watch for core.tab.role requires a surface".to_string()
        ))
    );
    assert_eq!(window.calls(), Vec::<String>::new());
    assert_eq!(
        window.send(
            3,
            "status.get",
            json!({"name": "core.tab.role", "surface": "a1"})
        ),
        Ok(no_role())
    );
    assert_eq!(window.calls(), ["role a1"]);
    assert_eq!(
        window.send(
            4,
            "status.get",
            json!({"name": "core.tab.role", "surface": "a1"})
        ),
        Ok(
            json!({"role": "reviewer", "generation": 2, "state": "ready", "seq": 0, "fingerprint": FINGERPRINT, "path": path("a1")})
        )
    );
    assert_eq!(window.calls(), Vec::<String>::new());
}

/// `core.tab.role` assigns the role through the host, answers the role status, which the status of the surface and its watch then
/// hold, and removes an earlier role failure of the tab; an error that the surface reported itself stays.
#[gpui_kit::test]
fn core_tab_role_assigns_the_role_and_answers_its_status(app: &mut TestAppContext) {
    let mut model = model();
    model.set_tab_error(
        "a1",
        shown_error("역할을 지정하지 못했습니다 · reviewer: disk full"),
    );
    model.set_tab_error("a2", shown_error("the surface failed"));
    let mut window = open_model(app, model);
    assert_eq!(
        window.send(
            1,
            "status.watch",
            json!({"name": "core.tab.role", "surface": "a1"})
        ),
        Ok(Value::Null)
    );
    window.calls();
    window.changes();
    let pending = json!({"role": "reviewer", "generation": 1, "state": "pending", "seq": 1,
        "fingerprint": FINGERPRINT, "path": path("a1")});
    assert_eq!(
        window.request(
            2,
            "core.tab.role",
            json!({"tab": "a1", "role": "reviewer"}),
            core()
        ),
        Ok(pending.clone())
    );
    assert_eq!(window.calls(), ["rolePut a1 \"reviewer\""]);
    assert_eq!(window.error("a1"), None);
    assert_eq!(
        window.send(
            3,
            "status.get",
            json!({"name": "core.tab.role", "surface": "a1"})
        ),
        Ok(pending.clone())
    );
    let changes = window.changes();
    let last = changes.last().expect("a change of the watch");
    assert_eq!(
        (&last["name"], &last["surface"]),
        (&json!("core.tab.role"), &json!("a1"))
    );
    let value: Value = serde_json::from_str(last["value"].as_str().expect("the text of the value"))
        .expect("the value");
    assert_eq!(value, pending);
    assert_eq!(
        window
            .request(
                4,
                "core.tab.role",
                json!({"tab": "a2", "role": "reviewer"}),
                core()
            )
            .map(|status| status["state"].clone()),
        Ok(json!("pending"))
    );
    assert_eq!(
        window.error("a2").map(|error| error.text),
        Some("the surface failed".to_string())
    );
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
}

/// A role that the host cannot assign is the answer of `core.tab.role` and the error of the tab in the layout, and the window shows
/// no error of its own for it; a tab that is in no layout of the window shows the failure in the error display of the window.
#[gpui_kit::test]
fn a_refused_role_is_the_answer_and_the_error_of_the_tab(app: &mut TestAppContext) {
    let mut window = open(app);
    let refusal = format!("role file {}: write failed: disk full", path("a1"));
    window.refuse(&refusal);
    assert_eq!(
        window.request(
            1,
            "core.tab.role",
            json!({"tab": "a1", "role": "reviewer"}),
            core()
        ),
        Err((-32000, refusal.clone()))
    );
    assert_eq!(
        window.error("a1").map(|error| error.text),
        Some(format!("역할을 지정하지 못했습니다 · reviewer: {refusal}"))
    );
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
    window.refuse("tab gone is in no stored layout");
    assert_eq!(
        window.request(
            2,
            "core.tab.role",
            json!({"tab": "gone", "role": null}),
            core()
        ),
        Err((-32000, "tab gone is in no stored layout".to_string()))
    );
    assert_eq!(
        window.failures(),
        [(
            "core.tab.role".to_string(),
            "역할을 지정하지 못했습니다 · null: tab gone is in no stored layout".to_string()
        )]
    );
    assert_eq!(
        window
            .request(
                3,
                "core.tab.role",
                json!({"tab": "a1", "role": "reviewer"}),
                core()
            )
            .map(|status| status["state"].clone()),
        Ok(json!("pending"))
    );
    assert_eq!(window.error("a1"), None);
}

/// `core.tab.role.confirm` confirms the fingerprint on the surface of its caller and answers the ready status; a stale fingerprint
/// answers the error of the host and shows no error of the window, and a caller without a surface is refused as invalid params.
#[gpui_kit::test]
fn core_tab_role_confirm_runs_on_the_surface_of_its_caller(app: &mut TestAppContext) {
    let mut window = open(app);
    let surface = json!({"kind": "surface", "surface": "a1"});
    window
        .request(
            1,
            "core.tab.role",
            json!({"tab": "a1", "role": "reviewer"}),
            core(),
        )
        .expect("the role is assigned");
    window.calls();
    assert_eq!(
        window.request(
            2,
            "core.tab.role.confirm",
            json!({"fingerprint": FINGERPRINT}),
            core()
        ),
        Err((
            -32602,
            "core.tab.role.confirm requires the surface of its caller".to_string()
        ))
    );
    assert_eq!(window.calls(), Vec::<String>::new());
    assert_eq!(
        window.request(
            3,
            "core.tab.role.confirm",
            json!({"fingerprint": "ffffffffffffffff"}),
            surface.clone()
        ),
        Err((
            -32000,
            format!(
                "stale fingerprint: read the role file again at {}",
                path("a1")
            )
        ))
    );
    let ready = json!({"role": "reviewer", "generation": 1, "state": "ready", "seq": 2,
        "fingerprint": FINGERPRINT, "path": path("a1")});
    assert_eq!(
        window.request(
            4,
            "core.tab.role.confirm",
            json!({"fingerprint": FINGERPRINT}),
            surface
        ),
        Ok(ready.clone())
    );
    assert_eq!(window.calls(), ["roleConfirm a1", "roleConfirm a1"]);
    assert_eq!(
        window.send(
            5,
            "status.get",
            json!({"name": "core.tab.role", "surface": "a1"})
        ),
        Ok(ready)
    );
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
}

/// `core.layout.open` with the start parameter role refuses a role that is no text and a role that roles.json does not define before
/// the layout changes, and gives the tab that it adds the role after the layout of the tab is stored, so the open answers with the
/// status of the tab pending; an open that selects that tab again assigns no role.
#[gpui_kit::test]
fn core_layout_open_gives_the_added_tab_its_role(app: &mut TestAppContext) {
    let mut window = open(app);
    window.calls();
    assert_eq!(
        window.request(
            1,
            "core.layout.open",
            json!({"card": "a", "plugin": "term", "params": {"role": 5}}),
            core()
        ),
        Err((-32000, "role 5 is not an agent role identifier".to_string()))
    );
    assert_eq!(
        window.request(
            2,
            "core.layout.open",
            json!({"card": "a", "plugin": "term", "params": {"role": "nobody"}}),
            core()
        ),
        Err((-32000, "unknown agent role nobody".to_string()))
    );
    assert_eq!(window.calls(), Vec::<String>::new());
    let open = json!({"card": "a", "plugin": "term", "params": {"role": "reviewer"}});
    let placed = window
        .request(3, "core.layout.open", open.clone(), core())
        .expect("the open with a role");
    let tab = placed["tab"].as_str().expect("the added tab").to_string();
    assert_eq!(placed["card"], json!("a"));
    assert_eq!(
        window.calls(),
        ["patch".to_string(), format!("rolePut {tab} \"reviewer\"")]
    );
    assert_eq!(
        window
            .send(
                4,
                "status.get",
                json!({"name": "core.tab.role", "surface": tab})
            )
            .map(|status| status["state"].clone()),
        Ok(json!("pending"))
    );
    assert_eq!(
        window.request(5, "core.layout.open", open, core()),
        Ok(placed)
    );
    assert_eq!(window.calls(), Vec::<String>::new());
}

/// A role write of `core.layout.open` that the host refuses is the answer of the open, and the added tab stays with the failure as
/// its error.
#[gpui_kit::test]
fn a_refused_role_of_an_open_leaves_the_tab_with_its_error(app: &mut TestAppContext) {
    let mut window = open(app);
    let refusal = "role file /config/agents/new/role.md: write failed: disk full";
    window.refuse(refusal);
    assert_eq!(
        window.request(
            1,
            "core.layout.open",
            json!({"card": "a", "plugin": "term", "params": {"role": "reviewer"}}),
            core()
        ),
        Err((-32000, refusal.to_string()))
    );
    let shell = window.shell.clone();
    let added: Vec<String> = window.cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .tab_errors
            .iter()
            .map(|(tab, error)| format!("{tab}: {}", error.text))
            .collect()
    });
    assert_eq!(added.len(), 1, "{added:?}");
    assert!(
        added[0].ends_with(&format!(
            ": 역할을 지정하지 못했습니다 · reviewer: {refusal}"
        )),
        "{added:?}"
    );
    assert_eq!(window.failures(), Vec::<(String, String)>::new());
}
