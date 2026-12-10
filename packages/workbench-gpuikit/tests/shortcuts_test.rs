//! The keys of the window run the workbench rows of `shortcuts.json` whose conditions hold
//! ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)): a key reaches the root of the window after the focused
//! element, and the first row of the key whose condition holds runs its command with its params.

#[path = "support/plugin_state.rs"]
mod plugin_state;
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
    declarations::{Shortcut, declarations},
    host_calls::Calls,
    platform::MAC_KEYS,
    shell::{Model, Project, Shell},
    shortcuts::{When, key_rows, keystroke, shortcut_row},
};

/// row is a workbench row of key with command, the condition when and no params.
fn row(key: &str, command: &str, when: &str) -> Shortcut {
    Shortcut {
        key: key.into(),
        owner: "workbench".into(),
        command: command.into(),
        menu: None,
        when: when.into(),
        params: None,
    }
}

/// parse reads a keystroke of GPUI as the window of the test platform reads it.
fn parse(key: &str) -> Result<gpui_kit::Keystroke, String> {
    gpui_kit::Keystroke::parse_with_os(key, gpui_kit::OperatingSystem::Linux)
        .map_err(|error| format!("the keystroke {key}: {error}"))
}

/// Every workbench row of the declared table has a keystroke and a known condition, and a row of a native menu or of a view is no
/// key of the window.
#[test]
fn the_window_reads_every_declared_workbench_row() {
    let table = declarations().shortcuts();
    let rows = key_rows(table, MAC_KEYS, &parse).expect("the rows of the window");
    let workbench = table.iter().filter(|row| row.owner == "workbench").count();
    assert_eq!(rows.len(), workbench);
}

/// A row whose condition the window does not know is an error that names the condition.
#[test]
fn a_row_without_a_known_condition_is_an_error() {
    let table = [row("cmd+k", "core.x", "The moon is full")];
    assert_eq!(
        key_rows(&table, MAC_KEYS, &parse).map(drop),
        Err("the shortcut condition \"The moon is full\" is unknown".to_string())
    );
    let table = [row(
        "cmd+o",
        "core.home.search.focus",
        "The project home is shown",
    )];
    let rows = key_rows(&table, MAC_KEYS, &parse).expect("the row");
    assert_eq!(rows[0].when, When::Home);
    assert_eq!(rows[0].params, json!({}));
}

/// project is the project id whose active space s1 holds the card a with the tab a1.
fn project(id: &str) -> Project {
    Project {
        id: id.into(),
        title: format!("project {id}"),
        root: format!("/projects/{id}"),
        pinned: false,
        settings: Map::new(),
        record: json!({
            "activeSpaceId": "s1",
            "spaces": [{"id": "s1", "title": "space 1", "layout": {
                "state": {"root": {"card": "a", "data": {"activeId": "a1", "tabs": [
                    {"id": "a1", "plugin": "notes", "title": "tab a1", "origin": {"directory": null}, "role": null},
                ]}}},
                "leader": "a",
                "lastCard": 1,
            }}],
        }),
    }
}

/// Window is a window of the workbench with the host calls that its shell made.
struct Window<'a> {
    shell: Entity<Shell>,
    cx: &'a mut VisualTestContext,
    calls: Arc<Mutex<Vec<(String, Value)>>>,
}

/// open opens a window of the projects p and q that shows the project home, or the project p when work, and draws a frame.
fn open(app: &mut TestAppContext, work: bool) -> Window<'_> {
    app.update(gpui_kit::init);
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = vec![
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": r#"<path d="M2 2h12"/>"#, "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.projects = vec![project("p"), project("q")];
    if work {
        model.open = vec!["p".into()];
        model.shown = Some("p".into());
    }
    let calls = Arc::new(Mutex::new(Vec::new()));
    let made = calls.clone();
    let host: Calls = Arc::new(move |name, argument| {
        made.lock()
            .expect("the calls")
            .push((name.to_string(), argument.clone()));
        match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            // The tab state store that the window reads when it opens is empty.
            "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
            // The tab files that the window lists when it opens are none.
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, host, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    let mut window = Window { shell, cx, calls };
    window.redraw();
    window
}

impl Window<'_> {
    /// redraw runs the pending work of the window and draws the next frame.
    fn redraw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
        self.cx.run_until_parked();
    }

    /// press presses the key of the row of command with params, as the platform of the test reads it, and draws the next frame.
    fn press(&mut self, command: &str, params: Value) {
        let table = declarations().shortcuts();
        let row = shortcut_row(table, command, &params).expect("the row");
        let key = keystroke(command, &row.key, MAC_KEYS).expect("the keystroke");
        self.cx.simulate_keystrokes(&key);
        self.redraw();
    }

    /// model returns the model of the shell.
    fn model<T>(&mut self, read: impl FnOnce(&Model) -> T) -> T {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| read(shell.read(cx).model()))
    }

    /// run runs command with params as an element of the window runs it.
    fn run(&mut self, command: &str, params: Value) {
        let shell = self.shell.clone();
        self.cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.perform(command, &params, cx);
                cx.notify();
            })
        });
        self.redraw();
    }

    /// writes returns the settings writes that the shell sent to the host.
    fn writes(&self) -> Vec<Value> {
        self.calls
            .lock()
            .expect("the calls")
            .iter()
            .filter(|(name, argument)| name == "workspace" && argument["kind"] == "settings")
            .map(|(_, argument)| argument["patch"].clone())
            .collect()
    }
}

/// The keys of the project home run from its search field, which holds the keyboard while the home is shown: Escape clears a query
/// of the field, ↓ selects the next row, the key of the removal asks to remove the selected row, and the key of the search gives the
/// field the keyboard again after it lost it.
#[test]
fn the_keys_of_the_project_home_run_from_its_search_field() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, false);
    window.cx.simulate_input("zz");
    window.redraw();
    assert_eq!(window.model(|model| model.query.clone()), "zz");
    window.press("core.home.search", json!({"query": ""}));
    assert_eq!(window.model(|model| model.query.clone()), "");
    window.cx.simulate_input("q");
    window.redraw();
    assert_eq!(
        window.model(|model| model.query.clone()),
        "q",
        "the field shows the cleared query"
    );
    window.press("core.home.search", json!({"query": ""}));
    window.press("core.home.select", json!({"step": 1}));
    assert_eq!(
        window.model(|model| model.selected.clone()),
        Some("q".into())
    );
    window.press("core.home.confirm", json!({"answer": "ask"}));
    assert_eq!(
        window.model(|model| model.confirming.clone()),
        Some("q".into())
    );
    window.cx.update(|window, cx| window.blur(cx));
    window.redraw();
    window.press("core.home.search.focus", json!({}));
    window.cx.simulate_input("p");
    window.redraw();
    assert_eq!(window.model(|model| model.query.clone()), "p");
}

/// The side keys toggle the window sidebars on the work screen while no text input has the keyboard, and leave the keys to the text
/// of a rename field.
#[test]
fn the_side_keys_toggle_the_sidebars_while_no_text_input_has_the_keyboard() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, true);
    for side in ["left", "right", "top", "bottom"] {
        window.press("core.sidebar.toggle", json!({"side": side}));
    }
    let sides: Vec<Vec<String>> = window
        .writes()
        .iter()
        .map(|patch| {
            patch
                .as_object()
                .expect("the patch")
                .keys()
                .cloned()
                .collect()
        })
        .collect();
    assert_eq!(sides, [["left"], ["right"], ["top"], ["bottom"]]);
    window.run("core.rename.begin", json!({"kind": "space", "id": "s1"}));
    window.press("core.sidebar.toggle", json!({"side": "left"}));
    assert_eq!(window.writes().len(), 4, "the rename field takes the key");
}

/// The key of the find field gives the find field of the settings tab the keyboard while the tab is shown.
#[test]
fn the_find_key_focuses_the_find_field_of_the_settings_tab() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, true);
    window.run("core.settings.open", json!({}));
    window.cx.update(|window, cx| window.blur(cx));
    window.redraw();
    window.press("core.settings-tab.find.focus", json!({}));
    window.cx.simulate_input("테마");
    window.redraw();
    let shell = window.shell.clone();
    let found = window.cx.update(|_, cx| {
        shell
            .read(cx)
            .fields()
            .settings_find
            .state()
            .read(cx)
            .value()
            .to_string()
    });
    assert_eq!(found, "테마");
    assert!(
        window.model(|model| model.failures.is_empty()),
        "the key runs without an error"
    );
}

/// Escape closes the list of the toasts and the notice center while they are open.
#[test]
fn escape_closes_the_toast_list_and_the_notice_center() {
    let mut app = TestAppContext::single();
    let mut window = open(&mut app, true);
    window.run("core.toasts.list", json!({"open": true}));
    window.press("core.toasts.list", json!({"open": false}));
    assert!(!window.model(|model| model.toast_list));
    window.run("core.notices.toggle", json!({}));
    assert!(window.model(|model| model.notices.open));
    window.press("core.notices.toggle", json!({}));
    assert!(!window.model(|model| model.notices.open));
}
