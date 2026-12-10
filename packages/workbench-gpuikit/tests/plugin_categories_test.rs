//! The status `core.plugin-categories`: the loaded and enabled plugins of each plugin category of core, `{category: [{id, name}]}`,
//! in the order of their ids, and an empty list for a category that no plugin serves
//! ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)).

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Shell},
};

/// CASES is the case file of the plugin categories, the one authored list of core.
const CASES: &str = include_str!("../../../docs/spec/cases/plugin-categories.json");

/// manifest returns the manifest of the plugin id with a surface that serves categories.
fn manifest(id: &str, name: &str, categories: &[&str]) -> Value {
    json!({
        "id": id, "name": name, "mark": "P", "icon": "<path d=\"M2 2h12\"/>",
        "surface": {"composition": {"kind": "view", "page": "index.html"}},
        "categories": categories,
    })
}

/// open opens a window of 1200 by 800 whose model loads manifests and draws its frames.
fn open<'a>(
    app: &'a mut TestAppContext,
    manifests: &[Value],
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    app.update(gpui_kit::init);
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let model = Model::declared("main", &environment, manifests).expect("the declared model");
    let binder = Rc::new(Binder::default());
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        _ => Ok(Value::Null),
    });
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, cx)
}

/// status reads the status `core.plugin-categories`: its value, or the message of its refusal.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Result<Value, String> {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status(
                "status.get",
                &json!({"name": "core.plugin-categories"}),
                &changed,
            )
        })
    })
    .map_err(|refusal| refusal.message)
}

/// Each category of core lists the loaded plugins that serve it in the order of their ids, and a category that no plugin serves lists
/// none.
// contract: plugin-categories.every-case
#[test]
fn the_status_lists_the_plugins_of_each_category_in_the_order_of_their_ids() {
    let mut app = TestAppContext::single();
    let (shell, cx) = open(
        &mut app,
        &[
            manifest("zeta", "Zeta", &["terminal"]),
            manifest("alpha", "Alpha", &["terminal", "tool"]),
            manifest("notes", "Notes", &[]),
        ],
    );
    let cases: Value = serde_json::from_str(CASES).expect("the case file of the plugin categories");
    let mut want = Map::new();
    for category in cases["categories"].as_array().expect("the categories") {
        want.insert(
            category.as_str().expect("a category").to_string(),
            json!([]),
        );
    }
    want.insert(
        "terminal".into(),
        json!([{"id": "alpha", "name": "Alpha"}, {"id": "zeta", "name": "Zeta"}]),
    );
    want.insert("tool".into(), json!([{"id": "alpha", "name": "Alpha"}]));
    assert_eq!(status(&shell, cx), Ok(Value::Object(want)));
}
