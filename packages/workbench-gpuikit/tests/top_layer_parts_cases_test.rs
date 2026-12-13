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

use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, WindowOptions, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
    top_layer::TopView,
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

/// spec_folder makes the plugin folder of the test name, which holds the spec of boxprobe.
fn spec_folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("top-layer-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("ui")).expect("the plugin folder");
    std::fs::write(folder.join("ui/main.json"), SPEC).expect("the spec");
    folder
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

/// lifted returns the kinds of the items of the top layer of the last request of sent, as a set in their order.
fn lifted(sent: &Arc<Mutex<Vec<Value>>>) -> Vec<String> {
    let last = sent.lock().expect("the sent requests").last().cloned();
    let mut kinds: Vec<String> = last
        .and_then(|request| request["topLayer"].as_array().cloned())
        // default: a request whose top layer draws nothing carries no member topLayer.
        .unwrap_or_default()
        .iter()
        .map(|item| kind(item["id"].as_str().expect("an item id")))
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds
}

// The host releases the window of the top layer while its items are empty and opens a new one at the next item, so the workbench
// draws the parts itself until the next window of the layer opens, and the items of an open part stay while that window opens.
// contract: gpuikit.top-layer.parts-return-after-the-layer-window-ends
#[test]
fn a_part_lies_above_the_native_views_again_after_the_window_of_the_layer_ended() {
    let folder = spec_folder("reopen");
    let mut app = TestAppContext::single();
    let (shell, cx, sent) = open(&mut app, model(&folder, None));
    for round in ["the first window", "the window after a release"] {
        assert_eq!(lifted(&sent), Vec::<String>::new(), "{round}: no part is open");
        perform(&shell, cx, "core.notices.toggle", json!({}));
        assert_eq!(lifted(&sent), ["notices"], "{round}: the part opens its layer");
        let layer = cx.update(|_, cx| {
            cx.open_window(WindowOptions::default(), |_, cx| {
                cx.new(|cx| TopView::new(shell.clone(), cx))
            })
            .expect("the window of the layer opens")
        });
        // The window of the workbench draws before the first frame of the layer.
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx)
        });
        assert_eq!(
            lifted(&sent),
            ["notices"],
            "{round}: the items stay until the layer draws its first frame"
        );
        cx.run_until_parked();
        assert_eq!(lifted(&sent), ["notices"], "{round}: the layer draws the part");
        perform(&shell, cx, "core.notices.toggle", json!({}));
        assert_eq!(lifted(&sent), Vec::<String>::new(), "{round}: the part closes");
        cx.update(|_, cx| {
            layer
                .update(cx, |_, window, _| window.remove_window())
                .expect("the window of the layer is open")
        });
        redraw(cx);
    }
    std::fs::remove_dir_all(&folder).expect("the plugin folder is removed");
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
    let folder = spec_folder("parts");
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
        let lifted = lifted(&sent);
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
