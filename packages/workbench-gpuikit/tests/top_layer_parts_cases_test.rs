//! The shared cases of the parts above the native views (`docs/spec/cases/top-layer-parts.json`,
//! [top layer](../../../docs/spec/native-surfaces.md#top-layer)): the gpuikit workbench lifts each open part by an item of the
//! member `topLayer` that it sends the host in `syncSurfaces`, so the kinds of the items of the last request are the parts above.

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
    host_calls::Calls,
    shell::{Model, Project, Shell},
};

/// SPEC is the surface spec main of boxprobe: a status text.
const SPEC: &str = r#"{"kind": "statusText", "expose": "boxprobe.title", "props": {"color": "fg", "text": "/title"}}"#;

/// manifest is boxprobe: a spec surface main with the presentations tab and layer.
fn manifest() -> Value {
    json!({"id": "boxprobe", "name": "Box probe", "mark": "B", "icon": r#"<path d="M0 0h16v16H0z"/>"#,
        "surface": {"composition": {"kind": "spec", "ui": "main"}, "presentations": ["tab", "layer"]},
        "ui": {"surfaces": {"main": {"spec": "ui/main.json", "state": {}}}},
        "service": {"page": "service.html"}})
}

/// model is the window main that shows the project p, whose card a holds the boxprobe tab tab-one and whose space holds the layer
/// tab-layer, shown when shown, and whose plugin folder is folder.
fn model(folder: &std::path::Path, layer: Option<bool>) -> Model {
    let environment =
        json!({"workspace": {"focus": "a", "grid": {"root": {"card": "a", "tabs": []}}}});
    let mut model =
        Model::declared("main", &environment, &[manifest()]).expect("the declared model");
    model
        .plugin_folders
        .insert("boxprobe".into(), folder.to_string_lossy().into_owned());
    let tab = |id: &str| json!({"id": id, "plugin": "boxprobe", "title": id, "origin": {"directory": null}});
    let mut layout = json!({
        "state": {"root": {"card": "a", "data": {"activeId": "tab-one", "tabs": [tab("tab-one")]}}},
        "leader": "a", "lastCard": 1, "focusedId": "a",
    });
    if let Some(shown) = layer {
        let mut seat = tab("tab-layer");
        seat["layer"] =
            json!({"frame": {"x": 80, "y": 90, "width": 300, "height": 200}, "shown": shown});
        layout["layers"] = json!([seat]);
    }
    model.projects = vec![Project {
        id: "p".into(),
        title: "p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({"activeSpaceId": "s1", "spaces": [{"id": "s1", "title": "s1", "layout": layout}]}),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    model
}

/// open opens the window of model and keeps the argument of each syncSurfaces call that the shell sends the host.
fn open(
    app: &mut TestAppContext,
    model: Model,
) -> (
    Entity<Shell>,
    &mut VisualTestContext,
    Arc<Mutex<Vec<Value>>>,
) {
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let sent = Arc::new(Mutex::new(Vec::new()));
    let calls: Calls = Arc::new({
        let sent = sent.clone();
        move |name, argument| match name {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            "appearance" => Ok(json!({"mode": "dark"})),
            "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
            "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
            "syncSurfaces" => {
                sent.lock()
                    .expect("the sent requests")
                    .push(argument.clone());
                Ok(json!({"ticket": 1, "placements": []}))
            }
            _ => Ok(plugin_state::answer(name).unwrap_or(Value::Null)),
        }
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    (shell, cx, sent)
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

/// perform runs command with params on the shell and draws the next frame.
fn perform(shell: &Entity<Shell>, cx: &mut VisualTestContext, command: &str, params: Value) {
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform(command, &params, cx);
            cx.notify();
        })
    });
    redraw(cx);
}

/// kind is the kind of the part of the top layer item id.
fn kind(id: &str) -> String {
    match id {
        "picker" => "picker".into(),
        "notices" => "notices".into(),
        _ if id.starts_with("spec ") => "specLayer".into(),
        _ if id.starts_with("toast") => "toast".into(),
        other => panic!("the top layer holds the item {other} of no kind of the cases"),
    }
}

// contract: surfaces.top-layer.parts-above-the-native-views
#[test]
fn the_parts_of_each_shared_case_lie_above_the_native_views() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/spec/cases/top-layer-parts.json"
    ))
    .expect("top-layer-parts.json is readable");
    let file: Value = serde_json::from_str(&text).expect("top-layer-parts.json is JSON");
    let cases = file["cases"].as_array().expect("the cases");
    assert!(!cases.is_empty(), "the file holds cases");
    let folder = std::env::temp_dir().join(format!("top-layer-parts-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("ui")).expect("the plugin folder");
    std::fs::write(folder.join("ui/main.json"), SPEC).expect("the spec");
    for case in cases {
        let name = case["name"].as_str().expect("the name");
        let parts: Vec<&str> = case["open"]
            .as_array()
            .expect("open")
            .iter()
            .map(|part| part.as_str().expect("a part"))
            .collect();
        let layer = if parts.contains(&"specLayer") {
            Some(true)
        } else if parts.contains(&"hiddenSpecLayer") {
            Some(false)
        } else {
            None
        };
        let mut app = TestAppContext::single();
        let (shell, cx, sent) = open(&mut app, model(&folder, layer));
        for part in &parts {
            match *part {
                "picker" => perform(
                    &shell,
                    cx,
                    "core.card.menu",
                    json!({"card": "a", "menu": "add"}),
                ),
                "toast" => perform(&shell, cx, "core.card.close", json!({"card": "none"})),
                "notices" => perform(&shell, cx, "core.notices.toggle", json!({})),
                "specLayer" | "hiddenSpecLayer" => {}
                other => panic!("{name}: gpuikit has no part {other}"),
            }
        }
        let last = sent.lock().expect("the sent requests").last().cloned();
        let mut lifted: Vec<String> = last
            .and_then(|request| request["topLayer"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .map(|item| kind(item["id"].as_str().expect("an item id")))
            .collect();
        lifted.sort();
        lifted.dedup();
        let mut want: Vec<String> = case["above"]
            .as_array()
            .expect("above")
            .iter()
            .map(|part| part.as_str().expect("a kind").to_string())
            .collect();
        want.sort();
        assert_eq!(lifted, want, "{name}");
    }
    std::fs::remove_dir_all(&folder).expect("the plugin folder is removed");
}
