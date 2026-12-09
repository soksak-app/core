//! The tab and page reports of the views of the gpuikit workbench ([tab reports](../../../docs/spec/plugins.md#tab-reports),
//! [plugin notices](../../../docs/spec/notifications.md#plugin-notices)): `tab.footer` sets the text that the content footer of the
//! card of the tab shows while the tab is active, which `core.grid` reports as `footer` and as the `status` of the card; `tab.notify`
//! gives the card of the tab a notice and `page.notify` gives the plugin of the view a notice, and `tab.progress`, `tab.done`,
//! `page.progress` and `page.done` move a progress notice, with the checks and the texts of the plugin API
//! (`packages/plugin-api/tab-notice.js`). The page and mygo answer the same (`packages/plugin-api/view-answer.js`,
//! `packages/workbench-mygo/src/view_calls.go`).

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

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// TITLE is the refusal of a notice title of another form.
const TITLE: &str = "a notice title must be 1 to 120 characters without control characters";

/// tab returns the stored tab id of notes.
fn tab(id: &str) -> Value {
    json!({"id": id, "plugin": "notes", "title": id, "role": null, "origin": {"directory": null}})
}

/// model returns the window main that shows the project p, whose card a selects the tab a1 and holds a2, and whose focused card b
/// holds b1.
fn model() -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let manifests = vec![json!({
        "id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M0 0h16v16H0z\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
    })];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    let root = json!({"cut": "x", "kids": [
        {"share": 0.5, "node": {"card": "a", "data": {"activeId": "a1", "tabs": [tab("a1"), tab("a2")]}}},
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
                "state": {"root": root}, "leader": "a", "lastCard": 2, "focusedId": "b",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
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
        match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            _ => Ok(Value::Null),
        }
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

/// Views sends the view calls of the views of notes and returns the result or the error message of each reply.
struct Views<'a> {
    shell: &'a Entity<Shell>,
    record: &'a Record,
    id: u64,
}

impl Views<'_> {
    /// call sends the view call command with params from the view of surface of generation 2.
    fn call(
        &mut self,
        cx: &mut VisualTestContext,
        surface: &str,
        command: &str,
        params: Value,
    ) -> Result<Value, String> {
        self.id += 1;
        let id = self.id;
        let call = json!({"surface": surface, "plugin": "notes", "generation": 2, "id": id, "command": command, "params": params});
        cx.update(|_, cx| {
            self.shell
                .update(cx, |shell, cx| shell.view_call(&call, cx))
        });
        settle(cx);
        let reply = self
            .record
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

/// card returns the entry of the card id in `core.grid`.
fn card(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    status(shell, cx, "core.grid")["cards"]
        .as_array()
        .expect("the cards")
        .iter()
        .find(|card| card["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("the grid reports no card {id}"))
}

/// footer returns the footer that `core.grid` reports for the tab id of the card a.
fn footer(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &str) -> Value {
    card(shell, cx, "a")["tabs"]
        .as_array()
        .expect("the tabs")
        .iter()
        .find(|tab| tab["id"] == id)
        .map(|tab| tab["footer"].clone())
        .unwrap_or_else(|| panic!("the card a reports no tab {id}"))
}

/// entry returns the entry id of `core.notices`.
fn entry(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: &Value) -> Value {
    status(shell, cx, "core.notices")["entries"]
        .as_array()
        .expect("the entries")
        .iter()
        .find(|entry| &entry["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("the center holds no entry {id}"))
}

/// A view reports the footer text of its tab, which `core.grid` reports as `footer` of the tab and, while the tab is active, as the
/// `status` of its card; null removes it, and a text of another form is refused.
#[test]
fn a_view_reports_the_footer_of_its_tab() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut views = Views {
        shell: &shell,
        record: &record,
        id: 0,
    };
    assert_eq!(
        views.call(cx, "a1", "tab.footer", json!("/work/inbox")),
        Ok(Value::Null)
    );
    assert_eq!(
        views.call(cx, "a2", "tab.footer", json!("other")),
        Ok(Value::Null)
    );
    assert_eq!(footer(&shell, cx, "a1"), json!("/work/inbox"));
    assert_eq!(footer(&shell, cx, "a2"), json!("other"));
    assert_eq!(
        card(&shell, cx, "a")["status"],
        json!("/work/inbox"),
        "the footer of the active tab"
    );
    assert_eq!(
        card(&shell, cx, "b")["status"],
        json!(""),
        "a tab without a footer"
    );
    for refused in [
        json!(""),
        json!("a\u{7}b"),
        json!("x".repeat(1025)),
        json!(7),
    ] {
        assert_eq!(
            views.call(cx, "a1", "tab.footer", refused.clone()),
            Err("a tab footer must be 1 to 1024 characters without control characters".to_string()),
            "{refused}"
        );
    }
    assert_eq!(
        views.call(cx, "a1", "tab.footer", Value::Null),
        Ok(Value::Null)
    );
    assert_eq!(footer(&shell, cx, "a1"), Value::Null);
    assert_eq!(card(&shell, cx, "a")["status"], json!(""));
}

/// A view gives the card of its tab a notice, which the status line of the card shows and the center keeps with the tab as its
/// source, and moves a progress notice to its end; fields of another form are refused with the texts of the plugin API, and a tab
/// that no card holds has no card notice.
#[test]
fn a_view_gives_the_card_of_its_tab_a_notice_and_moves_its_progress() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut views = Views {
        shell: &shell,
        record: &record,
        id: 0,
    };
    let id = views
        .call(
            cx,
            "a2",
            "tab.notify",
            json!({"kind": "warning", "title": "Build waits", "text": "2 jobs"}),
        )
        .expect("the id of the notice");
    assert!(id.is_string(), "{id}");
    let noticed = entry(&shell, cx, &id);
    assert_eq!(
        (&noticed["kind"], &noticed["title"], &noticed["text"]),
        (&json!("warning"), &json!("Build waits"), &json!("2 jobs"))
    );
    assert_eq!(
        (
            &noticed["source"]["kind"],
            &noticed["source"]["card"],
            &noticed["source"]["tab"],
            &noticed["source"]["plugin"]
        ),
        (&json!("card"), &json!("a"), &json!("a2"), &json!("notes"))
    );
    assert_eq!(
        card(&shell, cx, "a")["notice"],
        json!({"id": id, "kind": "warning", "title": "Build waits"})
    );
    for (params, error) in [
        (json!({"kind": "warning"}), TITLE.to_string()),
        (
            json!({"kind": "loud", "title": "t"}),
            "a notice kind must be success, info, warning, error or progress".to_string(),
        ),
        (
            json!({"kind": "info", "title": "t", "other": 1}),
            "a notice takes only kind, title, text, action and system; found other".to_string(),
        ),
        (json!([]), "a notice must be an object".to_string()),
        (
            json!({"kind": "info", "title": "t", "system": "yes"}),
            "a notice system must be true or false".to_string(),
        ),
    ] {
        assert_eq!(
            views.call(cx, "a1", "tab.notify", params.clone()),
            Err(error),
            "{params}"
        );
    }
    assert_eq!(
        views.call(
            cx,
            "zz",
            "tab.notify",
            json!({"kind": "info", "title": "t"})
        ),
        Err("no tab zz".to_string())
    );
    let progress = views
        .call(
            cx,
            "b1",
            "tab.notify",
            json!({"kind": "progress", "title": "Copying"}),
        )
        .expect("the id of the progress notice");
    assert_eq!(
        views.call(
            cx,
            "b1",
            "tab.progress",
            json!({"id": progress, "progress": 0.5})
        ),
        Ok(Value::Null)
    );
    assert_eq!(entry(&shell, cx, &progress)["progress"], json!(0.5));
    assert_eq!(
        views.call(
            cx,
            "b1",
            "tab.progress",
            json!({"id": progress, "progress": 2})
        ),
        Err(
            "a notice progress must be a number from 0 to 1, or null while the amount is unknown"
                .to_string()
        )
    );
    assert_eq!(
        views.call(
            cx,
            "b1",
            "tab.done",
            json!({"id": progress, "kind": "info", "title": "x"})
        ),
        Err("a finished notice must be success or error".to_string())
    );
    assert_eq!(
        views.call(
            cx,
            "b1",
            "tab.done",
            json!({"id": progress, "kind": "success", "title": "Copied"})
        ),
        Ok(Value::Null)
    );
    let done = entry(&shell, cx, &progress);
    assert_eq!(
        (&done["kind"], &done["title"]),
        (&json!("success"), &json!("Copied"))
    );
}

/// A view gives its plugin a notice that belongs to no card, with the plugin as its source, and moves a progress notice of it with
/// the checks of the tab notices.
#[test]
fn a_view_gives_its_plugin_a_notice_and_moves_its_progress() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app);
    let mut views = Views {
        shell: &shell,
        record: &record,
        id: 0,
    };
    let id = views
        .call(
            cx,
            "a1",
            "page.notify",
            json!({"kind": "info", "title": "Synced"}),
        )
        .expect("the id of the notice");
    let noticed = entry(&shell, cx, &id);
    assert_eq!(
        (&noticed["kind"], &noticed["title"], &noticed["source"]),
        (
            &json!("info"),
            &json!("Synced"),
            &json!({"kind": "plugin", "plugin": "notes"})
        )
    );
    assert_eq!(
        card(&shell, cx, "a")["notice"],
        Value::Null,
        "a page notice belongs to no card"
    );
    assert_eq!(
        views.call(
            cx,
            "a1",
            "page.notify",
            json!({"kind": "info", "title": ""})
        ),
        Err(TITLE.to_string())
    );
    let progress = views
        .call(
            cx,
            "a1",
            "page.notify",
            json!({"kind": "progress", "title": "Indexing"}),
        )
        .expect("the id of the progress notice");
    assert_eq!(
        views.call(
            cx,
            "a1",
            "page.progress",
            json!({"id": progress, "progress": null})
        ),
        Ok(Value::Null)
    );
    assert_eq!(
        views.call(
            cx,
            "a1",
            "page.progress",
            json!({"id": "", "progress": 0.1})
        ),
        Err("a notice id must be a non-empty string".to_string())
    );
    assert_eq!(
        views.call(
            cx,
            "a1",
            "page.done",
            json!({"id": progress, "kind": "error", "title": "Index failed"})
        ),
        Ok(Value::Null)
    );
    let done = entry(&shell, cx, &progress);
    assert_eq!(
        (&done["kind"], &done["title"], &done["source"]),
        (
            &json!("error"),
            &json!("Index failed"),
            &json!({"kind": "plugin", "plugin": "notes"})
        )
    );
}
