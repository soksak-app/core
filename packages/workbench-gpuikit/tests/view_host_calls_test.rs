//! The view calls of the gpuikit workbench that reach the host or another view ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)):
//! `runtime.links.open` opens a link through `linkOpen`, `runtime.clipboard.read`, `runtime.clipboard.writeText` and
//! `runtime.clipboard.persistPNG` reach the clipboard through `clipboardRead`, `clipboardReadViewPNG`, `clipboardWriteText` and
//! `clipboardPersistViewPNG`, `runtime.program.run` runs a declared program through `programRun`
//! ([program runs](../../../docs/spec/native-surfaces.md#program-runs)), and `runtime.command.run` runs a command of the plugin on a
//! named surface of the plugin, whose view answers it through `viewRequest` and `view-reply`.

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
    shell::{Model, Project, Shell},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// BINARY is the id of a PNG in the binary store of a view.
const BINARY: &str = "0123456789abcdef0123456789abcdef";

/// tab returns the stored tab id of notes.
fn tab(id: &str) -> Value {
    json!({"id": id, "plugin": "notes", "title": id, "role": null, "origin": {"directory": null}})
}

/// model returns the window main that shows the project p, whose card a holds the tab a1 and whose card b holds b1, both of notes,
/// which declares the command notes.save.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let manifests = vec![json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "exposes": {"commands": [{"name": "notes.save"}]},
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let root = json!({"cut": "x", "kids": [
        {"share": 0.5, "node": {"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1")]}}},
        {"share": 0.5, "node": {"card": "b", "data": {"activeId": "b1", "tabs": [tab("b1")]}}},
    ]});
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": root}, "leader": "a", "lastCard": 2, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// answer answers the host call name with argument as the host of the test does: the clipboard holds the text hello, no file URLs
/// and the PNG BINARY, a persisted PNG has the path /data/it's.png, and a program prints ok.
fn answer(name: &str, argument: &Value) -> Result<Value, String> {
    match name {
        _ if roles::is_read(name, argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "clipboardRead" if argument["type"] == "text" => {
            Ok(json!({"present": true, "type": "text", "text": "hello"}))
        }
        "clipboardRead" => Ok(json!({"present": false, "type": argument["type"]})),
        "clipboardReadViewPNG" => Ok(json!({"present": true, "type": "png", "binary": BINARY})),
        "clipboardPersistViewPNG" => Ok(json!({"path": "/data/it's.png"})),
        "programRun" => Ok(json!({"code": 0, "stdout": "ok", "stderr": "", "truncated": false})),
        _ => Ok(Value::Null),
    }
}

/// open opens a window of 1200 by 800 whose shell shows model, records each host call into the returned record, and draws frames
/// until its calls have run.
fn open(app: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let record: Record = Arc::default();
    let into = record.clone();
    let calls: Calls = Arc::new(move |name, argument| {
        into.lock()
            .expect("the record of the calls")
            .push((name.to_string(), argument.clone()));
        answer(name, &argument)
    });
    let model = model();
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

/// Views sends the view calls of the views of notes and reads their replies.
struct Views<'a> {
    shell: &'a Entity<Shell>,
    record: &'a Record,
    id: u64,
}

impl Views<'_> {
    /// send sends the view call command with params from the view of surface of generation 2 and returns its id.
    fn send(
        &mut self,
        cx: &mut VisualTestContext,
        surface: &str,
        command: &str,
        params: Value,
    ) -> u64 {
        self.id += 1;
        let call = json!({"surface": surface, "plugin": "notes", "generation": 2, "id": self.id, "command": command, "params": params});
        cx.update(|_, cx| {
            self.shell
                .update(cx, |shell, cx| shell.view_call(&call, cx))
        });
        settle(cx);
        self.id
    }

    /// reply returns the result or the error message of the reply to the view call id, None before the window replied.
    fn reply(&self, id: u64) -> Option<Result<Value, String>> {
        let reply = self
            .record
            .lock()
            .expect("the record of the calls")
            .iter()
            .rev()
            .find(|(name, argument)| name == "viewReply" && argument["id"] == json!(id))
            .map(|(_, argument)| argument.clone())?;
        Some(match reply.get("error") {
            Some(error) => Err(error["message"].as_str().expect("a message").to_string()),
            None => Ok(reply["result"].clone()),
        })
    }

    /// call sends the view call command with params from the view of surface and returns the reply.
    fn call(
        &mut self,
        cx: &mut VisualTestContext,
        surface: &str,
        command: &str,
        params: Value,
    ) -> Result<Value, String> {
        let id = self.send(cx, surface, command, params);
        self.reply(id)
            .unwrap_or_else(|| panic!("no reply to the view call {id} {command}"))
    }
}

/// calls returns the argument of each host call name, in their order.
fn calls(record: &Record, name: &str) -> Vec<Value> {
    record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(call, _)| call == name)
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// A view opens a link through the host; an empty or absent URL is refused and opens nothing.
#[test]
fn a_view_opens_a_link() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut views = Views {
        shell: &shell,
        record: &record,
        id: 0,
    };
    assert_eq!(
        views.call(
            cx,
            "a1",
            "runtime.links.open",
            json!("https://example.com/a")
        ),
        Ok(Value::Null)
    );
    for refused in [json!(""), Value::Null] {
        assert_eq!(
            views.call(cx, "a1", "runtime.links.open", refused.clone()),
            Err("view call runtime.links.open requires a non-empty URL".to_string()),
            "{refused}"
        );
    }
    assert_eq!(
        calls(&record, "linkOpen"),
        vec![json!({"url": "https://example.com/a"})]
    );
}

/// A view reads the text, the file URLs and the PNG of the clipboard, writes a text and persists a PNG of its binary store, whose
/// answer carries the path quoted for a shell; another kind, a value that is not a text and a PNG that is not the id of an upload
/// are refused.
#[test]
fn a_view_reads_and_writes_the_clipboard() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut views = Views {
        shell: &shell,
        record: &record,
        id: 0,
    };
    assert_eq!(
        views.call(cx, "a1", "runtime.clipboard.read", json!("text")),
        Ok(json!("hello"))
    );
    assert_eq!(
        views.call(cx, "a1", "runtime.clipboard.read", json!("fileURLs")),
        Ok(Value::Null),
        "an absent value"
    );
    assert_eq!(
        views.call(cx, "a1", "runtime.clipboard.read", json!("png")),
        Ok(json!({"present": true, "type": "png", "binary": BINARY}))
    );
    assert_eq!(
        views.call(cx, "a1", "runtime.clipboard.read", json!("html")),
        Err("view call runtime.clipboard.read html is not served".to_string())
    );
    assert_eq!(
        calls(&record, "clipboardRead"),
        vec![
            json!({"type": "text", "userInitiated": true}),
            json!({"type": "fileURLs", "userInitiated": true}),
        ]
    );
    assert_eq!(
        calls(&record, "clipboardReadViewPNG"),
        vec![json!({"surface": "a1", "userInitiated": true})]
    );
    assert_eq!(
        views.call(cx, "a1", "runtime.clipboard.writeText", json!("copied")),
        Ok(Value::Null)
    );
    assert_eq!(
        views.call(cx, "a1", "runtime.clipboard.writeText", json!(7)),
        Err("view call runtime.clipboard.writeText requires a string".to_string())
    );
    assert_eq!(calls(&record, "clipboardWriteText"), vec![json!("copied")]);
    assert_eq!(
        views.call(
            cx,
            "a1",
            "runtime.clipboard.persistPNG",
            json!({"binary": BINARY})
        ),
        Ok(json!({"path": "/data/it's.png", "shellQuotedPath": "'/data/it'\\''s.png'"}))
    );
    assert_eq!(
        views.call(
            cx,
            "a1",
            "runtime.clipboard.persistPNG",
            json!({"data": "iVBORw0KGgo="})
        ),
        Err(
            "view call runtime.clipboard.persistPNG takes the binary id of an upload, not base64 data"
                .to_string()
        )
    );
    assert_eq!(
        views.call(
            cx,
            "a1",
            "runtime.clipboard.persistPNG",
            json!({"binary": "XYZ"})
        ),
        Err("view call runtime.clipboard.persistPNG requires binary, the id of an upload to the binary path of the view".to_string())
    );
    assert_eq!(
        calls(&record, "clipboardPersistViewPNG"),
        vec![json!({"surface": "a1", "binary": BINARY})]
    );
}

/// A view runs a program that its plugin declares with the argument texts, an absent args being the empty list, and receives the
/// reply of the host; a call without a name or with args that are not texts is refused and runs nothing.
#[test]
fn a_view_runs_a_declared_program() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut views = Views {
        shell: &shell,
        record: &record,
        id: 0,
    };
    let ran = views.send(
        cx,
        "a1",
        "runtime.program.run",
        json!({"name": "git", "args": ["status"]}),
    );
    assert_eq!(
        views.reply(ran),
        Some(Ok(
            json!({"code": 0, "stdout": "ok", "stderr": "", "truncated": false})
        ))
    );
    let bare = views.send(cx, "a1", "runtime.program.run", json!({"name": "git"}));
    assert!(matches!(views.reply(bare), Some(Ok(_))));
    for (params, error) in [
        (
            json!({"args": []}),
            "view call runtime.program.run requires a non-empty name",
        ),
        (
            json!({"name": "git", "args": [1]}),
            "view call runtime.program.run args must be an array of texts",
        ),
        (
            json!("git"),
            "view call runtime.program.run requires an object",
        ),
    ] {
        assert_eq!(
            views.call(cx, "a1", "runtime.program.run", params.clone()),
            Err(error.to_string()),
            "{params}"
        );
    }
    assert_eq!(
        calls(&record, "programRun"),
        vec![
            json!({"surface": "a1", "id": ran, "name": "git", "args": ["status"]}),
            json!({"surface": "a1", "id": bare, "name": "git", "args": []}),
        ]
    );
}

/// A view runs a command of its plugin on a named surface of the plugin: the window delivers it to the view of that surface with the
/// calling view as the caller and answers the call with the reply of that view. A command of another plugin, a call without a
#[test]
fn a_status_watch_of_a_spec_tab_is_accepted_for_its_plugin() {
    use soksak_workbench_gpuikit::{
        placement::Held,
        status_watches::{self, Owner},
    };
    let surface = "tab-room";
    let mut held = Held::default();
    held.starts.insert(surface.into(), json!({"params":null,"origin":{"directory":null},"project":{"id":"p","root":"/p"},"section":null,"dialog":null}));
    let params = json!({"name":"probe.members","surface":surface});
    assert_eq!(
        status_watches::named_surface(
            &params,
            "probe",
            &Owner::Plugin("probe".into()),
            &held,
            |plugin, surface| plugin == "probe" && surface == "tab-room",
        ),
        Ok(Some(surface.into())),
        "a spec tab is held in starts but has no native seat in held.surfaces"
    );
}

/// A status watch that names a spec tab of the plugin of the view is accepted as soon as the window holds that tab, before any placement
/// answered with its start values: the service hears `ui.mounted` from the spec frame, and its section watches the tab at once, while
/// `held` changes only with the answer of a placement (F2175). A spec tab of another plugin is still refused.
#[test]
fn a_status_watch_of_a_spec_tab_is_accepted_before_its_placement() {
    use soksak_workbench_gpuikit::{
        placement::Held,
        status_watches::{self, Owner},
    };
    let held = Held::default();
    let params = json!({"name":"probe.members","surface":"tab-room"});
    let spec = |plugin: &str, surface: &str| plugin == "probe" && surface == "tab-room";
    assert_eq!(
        status_watches::named_surface(&params, "probe", &Owner::Plugin("probe".into()), &held, spec),
        Ok(Some("tab-room".into())),
        "a spec tab that the window holds is refused before its placement"
    );
    assert_eq!(
        status_watches::named_surface(&params, "other", &Owner::Plugin("other".into()), &held, spec),
        Err("view call runtime.status.watch surface tab-room is not a surface of other".to_string())
    );
}

/// surface and a surface that is not a surface of the plugin are refused.
#[test]
fn a_view_runs_a_command_of_its_plugin_on_a_named_surface() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut views = Views {
        shell: &shell,
        record: &record,
        id: 0,
    };
    assert_eq!(
        views.call(
            cx,
            "a1",
            "runtime.command.register",
            json!({"name": "notes.save"})
        ),
        Ok(Value::Null)
    );
    let run = views.send(
        cx,
        "b1",
        "runtime.command.run",
        json!({"name": "notes.save", "surface": "a1", "params": {"file": "a.md"}}),
    );
    let delivered = calls(&record, "viewRequest");
    assert_eq!(delivered.len(), 1, "{delivered:?}");
    let request = &delivered[0];
    assert_eq!(
        (
            &request["surface"],
            &request["command"],
            &request["params"],
            &request["caller"]
        ),
        (
            &json!("a1"),
            &json!("notes.save"),
            &json!({"file": "a.md"}),
            &json!({"kind": "surface", "surface": "b1"})
        )
    );
    assert_eq!(views.reply(run), None, "the call waits for the view");
    let replied = json!({"surface": "a1", "plugin": "notes", "id": request["id"], "generation": request["generation"],
        "result": {"saved": true}});
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_reply(&replied, cx)));
    settle(cx);
    assert_eq!(views.reply(run), Some(Ok(json!({"saved": true}))));
    for (params, error) in [
        (
            json!({"name": "other.save", "surface": "a1"}),
            "view call runtime.command.run other.save is not a command of notes",
        ),
        (
            json!({"name": "notes.save"}),
            "view call runtime.command.run requires a non-empty surface",
        ),
        (
            json!({"name": "notes.save", "surface": "zz"}),
            "view call runtime.command.run surface zz is not a surface of notes",
        ),
        (
            json!({"surface": "a1"}),
            "view call runtime.command.run requires a non-empty name",
        ),
    ] {
        assert_eq!(
            views.call(cx, "b1", "runtime.command.run", params.clone()),
            Err(error.to_string()),
            "{params}"
        );
    }
    assert_eq!(
        calls(&record, "viewRequest").len(),
        1,
        "a refusal delivers nothing"
    );
}
