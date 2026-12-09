//! The titles and the footers of the tabs of the gpuikit workbench ([tab reports](../../../docs/spec/plugins.md#tab-reports)): the
//! view call `tab.title` sets and removes the title that the tab shows in place of its name, `tab.footer` the text that the content
//! footer of its card shows while the tab is active, `core.grid` reports them as `label` and `footer` of the tab, the shown title as
//! `title` and the shown footer as `status` of the card, and the close of the tab withdraws them.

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
    tab_texts::{FOOTER_MAX, TITLE_MAX},
};

/// Record holds the host calls of the window, each with its argument.
type Record = Arc<Mutex<Vec<(String, Value)>>>;

/// model returns the model of the window main that shows the project p, whose space s1 holds the card main with the view tabs
/// tab-aaaaaa and tab-bbbbbb of notes, tab-aaaaaa active.
fn model() -> Model {
    model_of(json!({"composition": {"kind": "view", "page": "index.html"}}))
}

/// model_of returns the model of [model] whose plugin notes declares surface.
fn model_of(surface: Value) -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": surface}),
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

/// main_card returns the card main of `core.grid`.
fn main_card(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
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
        .cloned()
        .expect("the card main")
}

/// texts returns `(title, label, footer)` of each tab of the card main in `core.grid`, keyed by the tab, and the `status` of the card.
fn texts(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Map<String, Value>, Value) {
    let card = main_card(shell, cx);
    let tabs = card["tabs"]
        .as_array()
        .expect("the tabs of the card main")
        .iter()
        .map(|tab| {
            (
                tab["tab"]
                    .as_str()
                    .expect("the tab of a tab entry")
                    .to_string(),
                json!([tab["title"], tab["label"], tab["footer"]]),
            )
        })
        .collect();
    (tabs, card["status"].clone())
}

/// view_call sends the view call command with params from the view of the surface surface of generation 2 and returns the result
/// or the error message of its reply.
fn view_call(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    record: &Record,
    surface: &str,
    id: u64,
    command: &str,
    params: Value,
) -> Result<Value, String> {
    let call = json!({"surface": surface, "plugin": "notes", "generation": 2, "id": id, "command": command, "params": params});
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

/// stored returns the texts of tab id that reported no title and no footer: its stored name, and null label and footer.
fn stored(id: &str) -> Value {
    json!([format!("tab {id}"), null, null])
}

/// A view sets the title of its tab with `tab.title`, which `core.grid` reports as `label` and as the shown `title`, and removes it
/// with null; a text that is empty, holds a control character or holds more than 256 characters is refused and changes nothing; the
/// close of the tab withdraws the title ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_view_sets_and_removes_the_title_of_its_tab() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model());
    let call = |shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64, params: Value| {
        view_call(shell, cx, &record, "tab-bbbbbb", id, "tab.title", params)
    };
    assert_eq!(call(&shell, cx, 1, json!("Build log")), Ok(Value::Null));
    let mut shown = Map::new();
    shown.insert("tab-aaaaaa".into(), stored("tab-aaaaaa"));
    shown.insert("tab-bbbbbb".into(), json!(["Build log", "Build log", null]));
    assert_eq!(texts(&shell, cx).0, shown);
    let longest = "😀".repeat(TITLE_MAX);
    for (id, params) in (2..).zip([
        json!(""),
        json!("line\nbreak"),
        json!(format!("{longest}e")),
        json!(1),
    ]) {
        assert_eq!(
            call(&shell, cx, id, params.clone()),
            Err(format!(
                "view call tab.title requires a text of 1 to 256 characters without control characters or null, not {params}"
            ))
        );
    }
    assert_eq!(texts(&shell, cx).0, shown);
    assert_eq!(call(&shell, cx, 10, json!(longest)), Ok(Value::Null));
    shown.insert("tab-bbbbbb".into(), json!([longest, longest, null]));
    assert_eq!(texts(&shell, cx).0, shown);
    assert_eq!(call(&shell, cx, 11, Value::Null), Ok(Value::Null));
    shown.insert("tab-bbbbbb".into(), stored("tab-bbbbbb"));
    assert_eq!(texts(&shell, cx).0, shown);
    // The close of the tab withdraws its title, so a tab of the same identifier shows its stored name.
    assert_eq!(call(&shell, cx, 12, json!("Build log")), Ok(Value::Null));
    let closed = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.tab.close", &json!({"tab": "tab-bbbbbb"}), cx)
        })
    });
    assert!(closed.is_ok(), "core.tab.close: {closed:?}");
    settle(cx);
    let label = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .tab_label("tab-bbbbbb")
            .map(str::to_string)
    });
    assert_eq!(label, None);
}

/// A view sets the footer text of its tab with `tab.footer`, which `core.grid` reports as `footer` of the tab and, while the tab is
/// the active tab of its card, as `status` of the card; null removes it, a text of more than 1024 characters is refused, and the
/// close of the tab withdraws it ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
#[test]
fn a_view_sets_and_removes_the_footer_of_its_tab_which_its_card_shows_while_active() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model());
    let call = |shell: &Entity<Shell>,
                cx: &mut VisualTestContext,
                surface: &str,
                id: u64,
                params: Value| {
        view_call(shell, cx, &record, surface, id, "tab.footer", params)
    };
    assert_eq!(texts(&shell, cx).1, json!(""));
    // The footer of tab-bbbbbb, which is not active, is reported for the tab but not shown by the card.
    assert_eq!(
        call(&shell, cx, "tab-bbbbbb", 1, json!("~/build")),
        Ok(Value::Null)
    );
    let (tabs, status) = texts(&shell, cx);
    assert_eq!(
        tabs["tab-bbbbbb"],
        json!(["tab tab-bbbbbb", null, "~/build"])
    );
    assert_eq!(status, json!(""));
    let longest = "😀".repeat(FOOTER_MAX);
    assert_eq!(
        call(&shell, cx, "tab-aaaaaa", 2, json!(longest)),
        Ok(Value::Null)
    );
    assert_eq!(texts(&shell, cx).1, json!(longest));
    let refused = json!(format!("{longest}e"));
    assert_eq!(
        call(&shell, cx, "tab-aaaaaa", 3, refused.clone()),
        Err(format!(
            "view call tab.footer requires a text of 1 to 1024 characters without control characters or null, not {refused}"
        ))
    );
    assert_eq!(texts(&shell, cx).1, json!(longest));
    // The active tab changes, so the card shows the footer of tab-bbbbbb.
    let selected = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.tab.select", &json!({"tab": "tab-bbbbbb"}), cx)
        })
    });
    assert!(selected.is_ok(), "core.tab.select: {selected:?}");
    settle(cx);
    assert_eq!(texts(&shell, cx).1, json!("~/build"));
    assert_eq!(
        call(&shell, cx, "tab-bbbbbb", 4, Value::Null),
        Ok(Value::Null)
    );
    let (tabs, status) = texts(&shell, cx);
    assert_eq!(tabs["tab-bbbbbb"], stored("tab-bbbbbb"));
    assert_eq!(status, json!(""));
    // The close of tab-aaaaaa withdraws its footer.
    let closed = cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.answer("core.tab.close", &json!({"tab": "tab-aaaaaa"}), cx)
        })
    });
    assert!(closed.is_ok(), "core.tab.close: {closed:?}");
    settle(cx);
    let footer = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .tab_footer("tab-aaaaaa")
            .map(str::to_string)
    });
    assert_eq!(footer, None);
}

/// The title of a tab of a plugin with `surface.unload` that the view reports before the window read the tab state store waits for
/// the read of the store, `workspace {kind: "tabState"}`, and is kept as the `label` of the entry of the tab
/// ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
#[test]
fn a_title_of_a_tab_with_surface_unload_opens_the_store_and_is_kept_as_its_label() {
    let mut app = TestAppContext::single();
    let unload = json!({"composition": {"kind": "view", "page": "index.html"}, "unload": {"format": 1, "maxBytes": 64}});
    let (shell, cx, record) = open(&mut app, model_of(unload));
    assert_eq!(
        view_call(
            &shell,
            cx,
            &record,
            "tab-bbbbbb",
            1,
            "tab.title",
            json!("Build log")
        ),
        Ok(Value::Null)
    );
    let reads = record
        .lock()
        .expect("the record of the calls")
        .iter()
        .filter(|(name, argument)| name == "workspace" && argument["kind"] == "tabState")
        .count();
    assert_eq!(reads, 1);
    let stored = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .tab_states
            .label("tab-bbbbbb")
            .map(str::to_string)
    });
    assert_eq!(stored.as_deref(), Some("Build log"));
    assert_eq!(
        texts(&shell, cx).0["tab-bbbbbb"],
        json!(["Build log", "Build log", null])
    );
}
