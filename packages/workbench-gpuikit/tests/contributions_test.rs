//! The contributions to extension points of a window ([extension points](../../../docs/spec/plugins.md#extension-points)): the
//! published contribution cases of the plugin API run against the resolver from the copy in `tests/testdata/contributions.json`, which
//! `make check-exposure` holds equal to `contributions.json` of the plugin API, and a
//! window reports the resolved items in `core.contributions` and shows each invalid item through the error display.

#[path = "support/roles.rs"]
mod roles;

use std::{path::Path, rc::Rc, sync::Arc};

use gpui_kit::{TestAppContext, VisualTestContext, base::test_support, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    contributions::resolve,
    host_calls::Calls,
    plugin_state::accept,
    registry::Changed,
    shell::{Model, Shell},
};

/// Each published case gives the installed plugins and the items that the resolver returns in order.
#[test]
fn the_published_contribution_cases_resolve() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/testdata/contributions.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let file: Value =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let cases = file["cases"].as_array().expect("the cases");
    assert!(!cases.is_empty(), "{} holds no case", path.display());
    let failed: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let installed = case["installed"].as_array().expect("the installed plugins");
            match resolve(installed) {
                Ok(output) if Value::Array(output.clone()) == case["output"] => None,
                Ok(output) => Some(format!("{}: {}", case["id"], Value::Array(output))),
                Err(error) => Some(format!("{}: {error}", case["id"])),
            }
        })
        .collect();
    assert_eq!(failed, Vec::<String>::new());
}

/// entry returns the installed entry of the plugin id with the package `@x/<id>` and a plugin.json of the members members, with the
/// description, the maker, the mark and the icon that the reader of plugin.json requires. The provider probe has a surface, which
/// `extends` requires.
fn entry(id: &str, members: Value) -> Value {
    let mut manifest = json!({"description": format!("About {id}."), "maker": "soksak", "mark": "N",
                              "icon": "<path d=\"M2 2h12\"/>"});
    for (key, value) in members.as_object().expect("the members") {
        manifest[key] = value.clone();
    }
    json!({"id": id, "package": format!("@x/{id}"), "version": "1.0.0", "folder": format!("/installed/{id}"), "manifest": manifest})
}

/// A window built with the installed plugins reports their contributions in `core.contributions` as `{plugin, point, index, state,
/// reason}`, shows each invalid item as `<point>` contribution `<n>`: `<reason>` at `plugin <id> contribution <point> <n>`, and the page of a
/// plugin shows the line `<point>` contribution `<n>`: `<state>` of each of its contributions as core.settings-tab.plugins.contribution.
#[test]
fn a_window_reports_the_contributions_and_shows_an_invalid_item() {
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let entries = [
        entry(
            "probe",
            json!({"id": "probe", "name": "Probe", "surface": {"composition": {"kind": "view", "page": "index.html"}}, "extends": {"language": {"version": "1.2.0",
                   "schema": {"type": "object", "properties": {"extensions": {"type": "array", "items": {"type": "string"}}}}}}}),
        ),
        entry(
            "tidy",
            json!({"id": "tidy", "name": "Tidy", "contributes": {
                "probe.language": [
                    {"range": "^1.0.0", "module": "ui/a.js", "extensions": ["md"]},
                    {"range": "^1.0.0", "module": "ui/b.js", "extensions": "md"},
                ],
                "absent.format": [{"range": "^1.0.0", "module": "ui/c.js"}],
            }}),
        ),
    ];
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let accepted = accept(&json!({"plugins": entries})).expect("the installed plugins");
    let model = Model::accepted("main", &environment, accepted).expect("the accepted model");
    let calls: Calls = Arc::new(|name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.0.0", "available": null})),
        "pluginsState" => Ok(
            json!({"core": "1.0.0", "registry": null, "index": null, "folders": 2, "firstRun": false,
                                    "starter": null, "held": [], "installed": {"format": 3, "plugins": {}, "sidecars": {}}}),
        ),
        "sidecarsOutdated" => Ok(json!([])),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        _ => Ok(Value::Null),
    });
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    let changed: Changed = Rc::new(|_, _| {});
    let status = cx
        .update(|_, cx| {
            shell.update(cx, |shell, _| {
                shell.status(
                    "status.get",
                    &json!({"name": "core.contributions"}),
                    &changed,
                )
            })
        })
        .unwrap_or_else(|refusal| panic!("the status core.contributions: {refusal:?}"));
    assert_eq!(
        status,
        json!([
            {"plugin": "tidy", "point": "absent.format", "index": 0, "state": "provider-missing",
             "reason": "plugin absent is not installed or not enabled"},
            {"plugin": "tidy", "point": "probe.language", "index": 0, "state": "connected", "reason": null},
            {"plugin": "tidy", "point": "probe.language", "index": 1, "state": "invalid",
             "reason": "item does not match the schema of probe.language"},
        ])
    );
    let failures: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    });
    assert_eq!(
        failures,
        [
            "plugin tidy contribution probe.language 2: probe.language 기여 2: item does not match the schema of probe.language"
        ]
    );

    // The page of tidy shows one line for each of its contributions, and the page of probe none.
    let lines = |cx: &mut VisualTestContext, plugin: &str| {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.perform("core.settings.open", &json!({}), cx);
                shell.perform("core.settings-tab.plugin", &json!({"plugin": plugin}), cx);
            })
        });
        cx.run_until_parked();
        let texts = cx.update(|window, cx| {
            test_support::begin_frame(window);
            window.refresh();
            window.draw(cx).clear(cx);
            test_support::texts(window)
        });
        let named = binder
            .tree()
            .into_iter()
            .filter(|element| element.name == "core.settings-tab.plugins.contribution")
            .count();
        // The error display of an invalid item shows its title `<point> <the Korean word for contribution> <n>` (as in
        // src/contributions.rs) apart from its text, so a contribution line is the text that has the state after `: `.
        let shown: Vec<String> = texts
            .iter()
            .filter(|text| {
                text.visible() && text.text().contains(" 기여 ") && text.text().contains(": ")
            })
            .map(|text| text.text().to_string())
            .collect();
        (named, shown)
    };
    assert_eq!(
        lines(cx, "tidy"),
        (
            3,
            vec![
                "absent.format 기여 1: 제공자 없음".to_string(),
                "probe.language 기여 1: 연결됨".to_string(),
                "probe.language 기여 2: item does not match the schema of probe.language"
                    .to_string(),
            ]
        )
    );
    assert_eq!(lines(cx, "probe"), (0, Vec::new()));
}
