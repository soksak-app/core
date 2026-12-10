//! The theme of the views of the gpuikit workbench ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)): before the
//! workbench sends a `syncSurfaces` request that holds a view, it sends `setTheme` with the theme of the window, `{scheme, tokens}`,
//! whose tokens are the theme tokens of `themeTokens` of `workbench.json` with the values that the page workbench computes, and it sends
//! the theme again when its scheme changes. A refused `setTheme` refuses the placement of the views of its request, and the next
//! placement sends the theme again.

use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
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

/// The declaration copy of the workbench, whose `themeTokens` names the tokens and whose themes hold their colors.
const WORKBENCH: &str = include_str!("../src/workbench.json");

/// model returns the model of the window main that shows the project p, whose space s1 holds the card main with the view tab
/// tab-aaaaaa of notes, in the mode `system`, whose scheme the appearance of the system gives.
fn model() -> Model {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "notes", "title": "Notes"}]},
    }}});
    let manifests = [
        json!({"id": "notes", "name": "Notes", "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}}),
    ];
    let mut model = Model::declared("main", &environment, &manifests).expect("the declared model");
    model.common.insert("mode".into(), json!("system"));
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
                    "tabs": [{"id": "tab-aaaaaa", "plugin": "notes", "title": "tab a", "origin": {"directory": null}}],
                }}},
                "leader": "main", "lastCard": 1, "focusedId": "main",
            }}],
        }),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens a window of 1200 by 800 whose shell shows model with the system appearance dark, records each host call into the
/// returned record, and draws frames until its calls have run.
fn open(app: &mut TestAppContext, model: Model) -> (Entity<Shell>, &mut VisualTestContext, Record) {
    open_refusing(app, model, Arc::default())
}

/// open_refusing opens the window of open, whose host refuses each `setTheme` while refuse holds.
fn open_refusing(
    app: &mut TestAppContext,
    model: Model,
    refuse: Arc<AtomicBool>,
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
            "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
            "setTheme" if refuse.load(Ordering::SeqCst) => {
                Err("the theme store is gone".to_string())
            }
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

/// names returns the names of the calls of record in their order.
fn names(record: &Record) -> Vec<String> {
    let calls = record.lock().expect("the record of the calls");
    calls.iter().map(|(name, _)| name.clone()).collect()
}

/// themes returns the argument of each `setTheme` call of record in their order.
fn themes(record: &Record) -> Vec<Value> {
    let calls = record.lock().expect("the record of the calls");
    calls
        .iter()
        .filter(|(name, _)| name == "setTheme")
        .map(|(_, argument)| argument.clone())
        .collect()
}

/// expected returns the tokens of the theme midnight in scheme with the default shape settings, as tokensOf of the page workbench
/// computes the colors and the shape tokens.
fn expected(scheme: &str) -> Map<String, Value> {
    let declaration: Value = serde_json::from_str(WORKBENCH).expect("workbench.json");
    let theme = declaration["themes"]
        .as_array()
        .and_then(|themes| themes.iter().find(|theme| theme["name"] == "midnight"))
        .expect("the theme midnight");
    let mut tokens = Map::new();
    for (key, color) in theme[scheme].as_object().expect("the colors") {
        tokens.insert(format!("--{key}"), color.clone());
    }
    tokens.insert("--bw".into(), theme["shape"]["bw"].clone());
    tokens
}

#[test]
fn the_workbench_sends_every_theme_token_before_the_first_placement_of_a_view() {
    let mut app = TestAppContext::single();
    let (_shell, _cx, record) = open(&mut app, model());
    let calls = names(&record);
    let theme = calls.iter().position(|name| name == "setTheme");
    let sync = calls.iter().position(|name| name == "syncSurfaces");
    assert!(sync.is_some(), "the window placed no view: {calls:?}");
    assert!(
        theme.is_some_and(|theme| Some(theme) < sync),
        "setTheme does not go before the first syncSurfaces: {calls:?}"
    );
    let sent = &themes(&record)[0];
    assert_eq!(sent["scheme"], json!("dark"));
    let declaration: Value = serde_json::from_str(WORKBENCH).expect("workbench.json");
    let mut declared: Vec<&str> = declaration["themeTokens"]
        .as_array()
        .expect("themeTokens")
        .iter()
        .map(|name| name.as_str().expect("a token name"))
        .collect();
    declared.sort_unstable();
    let tokens = sent["tokens"].as_object().expect("the tokens of the theme");
    let mut names: Vec<&str> = tokens.keys().map(String::as_str).collect();
    names.sort_unstable();
    // Every token that themeTokens declares, 41 since the member palette --member-0 to --member-5 (F1987-6.99).
    assert_eq!(names.len(), 41);
    assert_eq!(names, declared);
    for (name, value) in expected("dark") {
        if tokens.contains_key(&name) {
            assert_eq!(tokens[&name], value, "the theme token {name}");
        }
    }
    for name in [
        "--acc-fg",
        "--r",
        "--half-gap",
        "--size",
        "--font",
        "--font-mono",
    ] {
        assert!(
            tokens[name].as_str().is_some_and(|value| !value.is_empty()),
            "the theme token {name} has no value"
        );
    }
}

#[test]
fn the_workbench_sends_the_theme_again_when_its_scheme_changes() {
    let mut app = TestAppContext::single();
    let (shell, cx, record) = open(&mut app, model());
    assert_eq!(
        themes(&record).len(),
        1,
        "the window sent no theme once: {:?}",
        names(&record)
    );
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.appearance(&json!({"mode": "light"}), cx)
        })
    });
    settle(cx);
    let sent = themes(&record);
    assert_eq!(
        sent.len(),
        2,
        "the window sent no theme after the scheme changed: {:?}",
        names(&record)
    );
    assert_eq!(sent[1]["scheme"], json!("light"));
    assert_eq!(sent[1]["tokens"]["--card"], expected("light")["--card"]);
    // A frame that changes no theme sends none.
    settle(cx);
    assert_eq!(themes(&record).len(), 2);
}

#[test]
fn a_refused_theme_refuses_the_placement_of_the_views_and_the_next_placement_sends_it_again() {
    let mut app = TestAppContext::single();
    let refuse = Arc::new(AtomicBool::new(true));
    let (shell, cx, record) = open_refusing(&mut app, model(), refuse.clone());
    let calls = names(&record);
    assert!(
        calls.iter().filter(|name| *name == "setTheme").count() >= 2,
        "the placement of the views did not send the refused theme again: {calls:?}"
    );
    assert!(
        !calls.iter().any(|name| name == "syncSurfaces"),
        "a view was placed after the host refused the theme: {calls:?}"
    );
    let failures = cx.update(|_, cx| shell.read(cx).model().failures.clone());
    assert!(
        failures
            .iter()
            .any(|failure| failure.text.contains("setTheme")
                && failure.text.contains("the theme store is gone")),
        "the window shows no error of the refused theme: {failures:?}"
    );
    // The host takes the theme again, and the next placement sends it before it places the view.
    refuse.store(false, Ordering::SeqCst);
    let before = names(&record).len();
    cx.simulate_resize(size(px(1100.), px(800.)));
    settle(cx);
    let after: Vec<String> = names(&record)[before..].to_vec();
    let theme = after.iter().position(|name| name == "setTheme");
    let sync = after.iter().position(|name| name == "syncSurfaces");
    assert!(
        sync.is_some(),
        "the next placement placed no view: {after:?}"
    );
    assert!(
        theme.is_some_and(|theme| Some(theme) < sync),
        "the next placement did not send the theme before the view: {after:?}"
    );
}
