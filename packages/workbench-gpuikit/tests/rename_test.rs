//! The rename of a project tab, a space tab and a group name in place ([headers](../../../docs/spec/groups.md#headers)): a double press
//! begins it and puts the rename field in the place of the name, the typed text sets its value, Enter commits it without the white space
//! at both ends, an empty name keeps the old one, Escape cancels it, and `core.rename` reports it.

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext,
    VisualTestContext, point, px, size,
};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Element},
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};

#[path = "support/roles.rs"]
mod roles;

/// card returns the stored card id with the tab tab.
fn card(id: &str, tab: &str) -> Value {
    json!({"card": id, "data": {"activeId": tab, "tabs": [{"id": tab, "plugin": "plain", "title": tab}]}})
}

/// model returns the model of the window main that shows the project p, whose active space s1 holds the group card g with the cards a
/// and c beside the card b.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let manifests = [
        json!({"id": "plain", "name": "Plain", "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "title": "project p",
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"cut": "x", "kids": [
                    {"share": 0.5, "node": {"box": "g", "data": {"name": "group g", "leader": "a"}, "inner": {"cut": "y", "kids": [
                        {"share": 0.5, "node": card("a", "tab-aaaaaa")},
                        {"share": 0.5, "node": card("c", "tab-cccccc")},
                    ]}}},
                    {"share": 0.5, "node": card("b", "tab-bbbbbb")},
                ]}},
                "leader": "g", "lastCard": 3, "focusedId": "a",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// Window is a window of 1200 by 800 whose shell shows the model, with its binder and the host calls `workspace` that it made.
struct Window<'a> {
    shell: Entity<Shell>,
    binder: Rc<Binder>,
    writes: Arc<Mutex<Vec<Value>>>,
    cx: &'a mut VisualTestContext,
}

/// open opens the window and draws a frame.
fn open(app: &mut TestAppContext) -> Window<'_> {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let writes = Arc::new(Mutex::new(Vec::new()));
    let calls: Calls = Arc::new({
        let writes = writes.clone();
        move |name, args| match name {
            _ if roles::is_read(name, &args) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            // The tab state store that the window reads when it opens is empty.
            "workspace" if args["kind"] == "tabState" => Ok(Value::Null),
            // The listing of the tab file folders that the window reconciles when it opens holds none; it is a read, no write.
            "workspace" if args["kind"] == "tabFiles" => Ok(json!([])),
            "workspace" => {
                writes.lock().expect("the writes").push(args);
                Ok(Value::Null)
            }
            _ => Ok(Value::Null),
        }
    });
    let drawn = binder.clone();
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(drawn, model(), calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    Window {
        shell,
        binder,
        writes,
        cx,
    }
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

impl Window<'_> {
    /// answer runs command with params as a request of the endpoint does, draws the next frame and returns the answer.
    fn answer(&mut self, command: &str, params: Value) -> Result<Value, String> {
        let shell = self.shell.clone();
        let answered = self
            .cx
            .update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, &params, cx)));
        redraw(self.cx);
        answered
    }

    /// status reads the status name of the window.
    fn status(&mut self, name: &str) -> Value {
        let changed: Changed = Rc::new(|_, _| {});
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| {
                shell.update(cx, |shell, _| {
                    shell.status("status.get", &json!({"name": name}), &changed)
                })
            })
            .unwrap_or_else(|refusal| panic!("the status {name}: {refusal:?}"))
    }

    /// named returns the elements of name of the last frame.
    fn named(&self, name: &str) -> Vec<Element> {
        self.binder
            .tree()
            .into_iter()
            .filter(|element| element.name == name)
            .collect()
    }

    /// double_press presses the centre of the element twice as a double click does, and draws the next frame.
    fn double_press(&mut self, element: &Element) {
        let bounds = element.bounds.expect("a drawn element");
        let at = point(
            bounds.origin.x + bounds.size.width / 2.,
            bounds.origin.y + bounds.size.height / 2.,
        );
        for click_count in [1, 2] {
            self.cx.simulate_event(MouseDownEvent {
                position: at,
                button: MouseButton::Left,
                modifiers: Modifiers::none(),
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                position: at,
                button: MouseButton::Left,
                modifiers: Modifiers::none(),
                click_count,
            });
        }
        redraw(self.cx);
    }

    /// record returns the stored record of the project.
    fn record(&mut self) -> Value {
        let shell = self.shell.clone();
        self.cx
            .update(|_, cx| shell.read(cx).model().projects[0].record.clone())
    }
}

#[gpui_kit::test]
fn a_double_press_on_a_project_tab_renames_the_project_through_the_host(app: &mut TestAppContext) {
    let mut window = open(app);
    assert_eq!(window.status("core.rename"), Value::Null);
    assert!(window.named("core.rename.input").is_empty());
    let tab = window.named("core.project-tab").remove(0);
    window.double_press(&tab);
    assert_eq!(
        window.status("core.rename"),
        json!({"kind": "project", "id": "p", "value": "project p"})
    );
    let fields = window.named("core.rename.input");
    assert_eq!(fields.len(), 1, "the field stands in the place of the tab");
    assert_eq!(fields[0].role, Some("textbox"));
    assert!(window.named("core.project-tab").is_empty());
    // The field holds the whole name selected, so typing replaces it.
    window.cx.simulate_input("  new name ");
    window.cx.simulate_keystrokes("enter");
    redraw(window.cx);
    assert_eq!(window.status("core.rename"), Value::Null);
    assert_eq!(
        *window.writes.lock().expect("the writes"),
        [json!({"kind": "patch", "id": "p", "patch": {"title": "new name"}})],
        "the commit stores the trimmed title once"
    );
    assert_eq!(window.record()["title"], "new name");
    assert_eq!(window.named("core.project-tab").len(), 1);
}

#[gpui_kit::test]
fn a_space_rename_commits_the_trimmed_name_and_an_empty_name_keeps_the_old_one(
    app: &mut TestAppContext,
) {
    let mut window = open(app);
    let tab = window.named("core.space-tab").remove(0);
    window.double_press(&tab);
    assert_eq!(
        window.status("core.rename"),
        json!({"kind": "space", "id": "s1", "value": "space 1"})
    );
    assert_eq!(
        window.answer("core.rename.set", json!({"value": " work "})),
        Ok(Value::Null)
    );
    assert_eq!(window.status("core.rename")["value"], " work ");
    assert_eq!(
        window.answer("core.rename.commit", json!({})),
        Ok(Value::Null)
    );
    assert_eq!(window.record()["spaces"][0]["title"], "work");
    assert_eq!(
        window.answer("core.rename.begin", json!({"kind": "space", "id": "s1"})),
        Ok(Value::Null)
    );
    window
        .answer("core.rename.set", json!({"value": "   "}))
        .expect("the set");
    window
        .answer("core.rename.commit", json!({}))
        .expect("the empty commit");
    assert_eq!(
        window.record()["spaces"][0]["title"],
        "work",
        "an empty name keeps the old one"
    );
    assert_eq!(
        window.answer("core.rename.commit", json!({})),
        Err("nothing is being renamed".to_string())
    );
    assert_eq!(
        window.answer("core.rename.set", json!({"value": "x"})),
        Err("nothing is being renamed".to_string())
    );
    assert_eq!(
        window.answer("core.rename.begin", json!({"kind": "space", "id": "s9"})),
        Err("no space s9".to_string())
    );
    assert_eq!(
        window.answer("core.rename.begin", json!({"kind": "project", "id": "q"})),
        Err("no project q".to_string())
    );
}

// contract: group.rename.renames-the-group-in-place
#[test]
fn escape_cancels_a_rename_and_a_group_name_renames_its_group() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app);
    let name = window.named("core.group.name").remove(0);
    window.double_press(&name);
    assert_eq!(
        window.status("core.rename"),
        json!({"kind": "group", "id": "g", "value": "group g"})
    );
    assert_eq!(window.named("core.rename.input").len(), 1);
    assert!(
        window.named("core.group.name").is_empty(),
        "the field takes the place of the name"
    );
    window.cx.simulate_keystrokes("escape");
    redraw(window.cx);
    assert_eq!(window.status("core.rename"), Value::Null);
    assert_eq!(window.named("core.group.name").len(), 1);

    window
        .answer("core.rename.begin", json!({"kind": "group", "id": "g"}))
        .expect("the begin");
    window
        .answer("core.rename.set", json!({"value": " tools "}))
        .expect("the set");
    window
        .answer("core.rename.commit", json!({}))
        .expect("the commit");
    let root = &window.record()["spaces"][0]["layout"]["state"]["root"];
    assert_eq!(root["kids"][0]["node"]["data"]["name"], "tools");
    assert_eq!(
        window.named("core.group.name").len(),
        1,
        "the name shows again after the commit"
    );
    window
        .answer("core.rename.begin", json!({"kind": "group", "id": "g"}))
        .expect("the begin");
    window
        .answer("core.rename.set", json!({"value": "   "}))
        .expect("the set");
    window
        .answer("core.rename.commit", json!({}))
        .expect("the commit");
    let root = &window.record()["spaces"][0]["layout"]["state"]["root"];
    assert_eq!(
        root["kids"][0]["node"]["data"]["name"], "tools",
        "an empty name keeps the name"
    );
    assert_eq!(
        window.answer(
            "core.group.rename",
            json!({"group": "g", "name": " tools "})
        ),
        Ok(json!({"group": "g", "name": "tools"}))
    );
    assert_eq!(
        window.answer("core.group.rename", json!({"group": "b", "name": "x"})),
        Err("card b is not a group".to_string())
    );
    assert_eq!(
        window.answer("core.space.rename", json!({"id": "s1", "title": "home"})),
        Ok(Value::Null)
    );
    assert_eq!(window.record()["spaces"][0]["title"], "home");
}
