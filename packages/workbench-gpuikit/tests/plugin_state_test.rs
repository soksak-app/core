//! The plugin state of a window ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)): the
//! read of `pluginsState` and `sidecarsOutdated`, the plugin list of the loaded, the installed and the registry plugins, and the
//! status `core.plugins`.

#[path = "support/roles.rs"]
mod roles;

use std::{
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    plugin_state::{Left, Loaded, Release, StateRead, accept, status},
    plugins::LoadedPlugin,
    registry::Changed,
    shell::{Model, Shell},
};

/// version returns a registry version of a plugin with the core range engines, the sidecars and the plugin dependencies plugins.
fn version(version: &str, engines: &str, sidecars: Value, plugins: Value) -> Value {
    json!({"version": version, "release": {"url": format!("https://example.com/{version}.tgz"), "sha256": "0".repeat(64)},
           "engines": {"soksak": engines}, "sidecars": sidecars, "plugins": plugins})
}

/// entry returns the registry entry of the plugin id with the package `@x/<id>`, the update date updated and versions.
fn entry(id: &str, updated: &str, versions: Vec<Value>) -> Value {
    json!({"id": id, "package": format!("@x/{id}"), "name": format!("Name {id}"), "description": format!("about {id}"),
           "license": "MIT", "repository": "https://example.com/x", "maker": "soksak", "categories": ["tool"],
           "updated": updated, "installs": 12, "versions": versions})
}

/// index returns a registry index of plugins whose version 1.0.0 of epsilon is revoked.
fn index(plugins: Vec<Value>) -> Value {
    json!({"format": 4, "plugins": plugins, "sidecars": [], "packs": [],
           "revoked": {"plugins": [{"id": "epsilon", "version": "1.0.0", "reason": "broken"}], "sidecars": []}})
}

/// installed returns an installed plugin of version, enabled or not, with the sidecar ranges sidecars.
fn installed(version: &str, enabled: bool, sidecars: Value) -> Value {
    json!({"version": version, "path": format!("/plugins/x/{version}"), "enabled": enabled, "sidecars": sidecars})
}

/// state returns the answer of `pluginsState` for the running core 1.4.0 with installed and index.
fn state(installed: Value, index: Value) -> Value {
    json!({"core": "1.4.0", "registry": "https://example.com/index.json", "index": index,
           "installed": {"format": 3, "plugins": installed, "sidecars": {"@x/tty": {"version": "2.1.0", "path": "/s"}}},
           "folders": 3, "firstRun": false, "starter": null, "held": []})
}

/// loaded returns the loaded plugins of manifests.
fn loaded(manifests: &[Value]) -> Vec<LoadedPlugin> {
    manifests
        .iter()
        .map(|manifest| LoadedPlugin::read(manifest).expect("a loaded plugin"))
        .collect()
}

/// The plugins that the window loaded are listed `loaded` before the state is read, with the description and the composition of
/// their manifests, the sidecars of their dependencies and null for each field that needs the state.
#[test]
fn the_loaded_plugins_are_listed_before_the_state_is_read() {
    let plugins = loaded(&[
        json!({"id": "notes", "name": "Notes", "description": "Notes.", "mark": "N", "icon": "<path/>",
               "surface": {"composition": {"kind": "view", "page": "index.html"}}, "dependencies": {"@x/tty": "^2.0.0"}}),
    ]);
    let (releases, left) = (BTreeMap::new(), BTreeMap::new());
    let value = status(
        None,
        &Loaded {
            plugins: &plugins,
            releases: &releases,
            left: &left,
        },
        None,
    )
    .expect("the status");
    assert_eq!(
        value,
        json!({"core": null, "registry": null, "error": null, "operation": null, "reload": false, "updates": [],
               "held": [], "outdated": [], "plugins": [{
            "id": "notes", "name": "Notes", "description": "Notes.", "state": "loaded", "composition": "view",
            "installed": null, "latest": null, "incompatible": false,
            "sidecars": [{"name": "@x/tty", "range": "^2.0.0", "version": null}],
            "dependencies": null, "needs": null, "package": null, "maker": null, "categories": null, "updated": null}]})
    );
}

/// The list holds each loaded, installed and registry plugin by id: a loaded plugin whose installed version is the loaded one is
/// `loaded`, another installed version is `reload`, a disabled plugin `disabled` and a registry plugin `available`; `latest` is the
/// newest accepted version, `incompatible` tells a registry plugin without one, a plugin with only revoked versions is left out, the
/// dependencies are the ids of the packages of the selected version, and `updates` lists the installed plugins with a newer latest.
#[test]
fn the_list_joins_the_loaded_the_installed_and_the_registry_plugins() {
    let none = json!({});
    let answer = state(
        json!({
            "alpha": installed("1.0.0", true, json!({"@x/tty": "^2.0.0"})),
            "beta": installed("1.0.0", false, json!({})),
            "zeta": installed("0.9.0", true, json!({})),
        }),
        index(vec![
            entry(
                "alpha",
                "2026-11-30",
                vec![
                    version("1.0.0", "^1.0.0", none.clone(), none.clone()),
                    version("1.1.0", "^1.0.0", none.clone(), none.clone()),
                    version("2.0.0", "^2.0.0", none.clone(), none.clone()),
                ],
            ),
            entry(
                "gamma",
                "2026-12-01",
                vec![version(
                    "2.0.0",
                    "^1.0.0",
                    json!({"@x/tty": "^2.0.0"}),
                    json!({"@x/alpha": "^1.0.0", "@x/delta": "^1.0.0"}),
                )],
            ),
            entry(
                "delta",
                "2026-12-02",
                vec![version("1.0.0", "^3.0.0", none.clone(), none.clone())],
            ),
            entry(
                "epsilon",
                "2026-12-03",
                vec![version("1.0.0", "^1.0.0", none.clone(), none.clone())],
            ),
        ]),
    );
    let read = StateRead::read(&answer, &json!([])).expect("the read");
    let plugins = loaded(&[
        json!({"id": "alpha", "name": "Alpha", "description": "Alpha."}),
        json!({"id": "zeta", "name": "Zeta"}),
    ]);
    let releases = BTreeMap::from([
        (
            "alpha".to_string(),
            Release {
                package: "@x/alpha".to_string(),
                version: "1.0.0".to_string(),
            },
        ),
        (
            "zeta".to_string(),
            Release {
                package: "@x/zeta".to_string(),
                version: "1.0.0".to_string(),
            },
        ),
    ]);
    let left = BTreeMap::new();
    let value = status(
        Some(&Ok(read)),
        &Loaded {
            plugins: &plugins,
            releases: &releases,
            left: &left,
        },
        None,
    )
    .expect("the status");
    let rows: BTreeMap<&str, &Value> = value["plugins"]
        .as_array()
        .expect("the plugins")
        .iter()
        .map(|row| (row["id"].as_str().expect("an id"), row))
        .collect();
    assert_eq!(
        rows.keys().copied().collect::<Vec<_>>(),
        ["alpha", "beta", "delta", "gamma", "zeta"]
    );
    let states: Vec<&Value> = rows.values().map(|row| &row["state"]).collect();
    assert_eq!(
        states,
        [
            &json!("loaded"),
            &json!("disabled"),
            &json!("available"),
            &json!("available"),
            &json!("reload")
        ]
    );
    assert_eq!(
        rows["alpha"]["sidecars"],
        json!([{"name": "@x/tty", "range": "^2.0.0", "version": "2.1.0"}])
    );
    assert_eq!(rows["alpha"]["latest"], json!("1.1.0"));
    assert_eq!(rows["alpha"]["description"], json!("Alpha."));
    assert_eq!(rows["beta"]["name"], json!("beta"));
    assert_eq!(rows["beta"]["description"], Value::Null);
    assert_eq!(rows["delta"]["incompatible"], json!(true));
    assert_eq!(rows["delta"]["sidecars"], Value::Null);
    assert_eq!(rows["delta"]["dependencies"], Value::Null);
    assert_eq!(rows["gamma"]["name"], json!("Name gamma"));
    assert_eq!(rows["gamma"]["dependencies"], json!(["alpha", "delta"]));
    assert_eq!(rows["gamma"]["needs"], json!(["delta"]));
    assert_eq!(
        rows["gamma"]["sidecars"],
        json!([{"name": "@x/tty", "range": "^2.0.0", "version": "2.1.0"}])
    );
    assert_eq!(
        (
            &rows["gamma"]["package"],
            &rows["gamma"]["maker"],
            &rows["gamma"]["updated"]
        ),
        (&json!("@x/gamma"), &json!("soksak"), &json!("2026-12-01"))
    );
    assert_eq!(value["reload"], json!(true));
    assert_eq!(
        value["updates"],
        json!([{"id": "alpha", "installed": "1.0.0", "latest": "1.1.0"}])
    );
    assert_eq!(
        (&value["core"], &value["error"]),
        (&json!("1.4.0"), &Value::Null)
    );
}

/// A read is refused for a `folders` that is no count, for an index plugin whose update date is not a day of the form YYYY-MM-DD,
/// and the status for a selected version whose plugin dependency no plugin of the index has.
#[test]
fn a_state_of_another_form_is_refused() {
    let mut answer = state(json!({}), index(Vec::new()));
    answer.as_object_mut().expect("the state").remove("folders");
    assert_eq!(
        StateRead::read(&answer, &json!([])).map(drop),
        Err("plugin state: folders is not a count of plugin folders, it has undefined".to_string())
    );
    let none = json!({});
    let dated = state(
        json!({}),
        index(vec![entry(
            "gamma",
            "1 Dec 2026",
            vec![version("1.0.0", "^1.0.0", none.clone(), none.clone())],
        )]),
    );
    assert_eq!(
        StateRead::read(&dated, &json!([])).map(drop),
        Err(
            "registry index: plugin gamma: updated 1 Dec 2026 is not a day of the form YYYY-MM-DD"
                .to_string()
        )
    );
    let unknown = state(
        json!({}),
        index(vec![entry(
            "gamma",
            "2026-12-01",
            vec![version(
                "1.0.0",
                "^1.0.0",
                none,
                json!({"@x/nobody": "^1.0.0"}),
            )],
        )]),
    );
    let read = StateRead::read(&unknown, &json!([])).expect("the read");
    let (releases, left) = (
        BTreeMap::<String, Release>::new(),
        BTreeMap::<String, Left>::new(),
    );
    assert_eq!(
        status(Some(&Ok(read)), &Loaded { plugins: &[], releases: &releases, left: &left }, None).map(drop),
        Err("registry index: plugin gamma 1.0.0: plugins names @x/nobody, which no plugin of the index has".to_string())
    );
}

/// Host answers `pluginsState` with the answer that state holds, or fails with its error, `sidecarsOutdated` with no sidecar, the
/// appearance as dark and the application update without a candidate.
type Host = Arc<Mutex<Result<Value, String>>>;

/// environment returns the environment declaration of the windows of the tests, whose new space holds one empty card.
fn environment() -> Value {
    json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}})
}

/// open opens a window whose host is host and returns its shell.
fn open(app: &mut TestAppContext, host: Host) -> (Entity<Shell>, &mut VisualTestContext) {
    let model = Model::declared("main", &environment(), &[]).expect("the declared model");
    open_model(app, host, model)
}

/// open_model opens a window of model whose host is host and returns its shell.
fn open_model(
    app: &mut TestAppContext,
    host: Host,
    model: Model,
) -> (Entity<Shell>, &mut VisualTestContext) {
    app.update(gpui_kit::init);
    let calls: Calls = Arc::new(move |name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        // The host answers a layout preparation with its ticket and placements
        // ([placement sequence](../../../docs/spec/native-surfaces.md#placement-sequence)).
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        "pluginsState" => host.lock().map_err(|error| error.to_string())?.clone(),
        "sidecarsOutdated" => Ok(json!([])),
        "appearance" => Ok(json!({"mode": "dark"})),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "appUpdateState" => Ok(json!({"version": "1.4.0", "available": null})),
        _ => Ok(Value::Null),
    });
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    (shell, cx)
}

/// errors returns the errors that the window showed as `<place>: <text>`.
fn errors(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    })
}

/// reread reads the plugin state again as `window-active` does.
fn reread(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| shell.update(cx, |shell, cx| shell.window_active(cx)));
    cx.run_until_parked();
}

/// plugins reads the status core.plugins.
fn plugins(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Value {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": "core.plugins"}), &changed)
        })
    })
    .unwrap_or_else(|refusal| panic!("the status core.plugins: {refusal:?}"))
}

/// A state that cannot be read shows the line that the plugin state could not be read, with `<message>` once and lists no plugin; an index that cannot be read
/// shows the line that the registry could not be read, with `<message>` and keeps the installed plugins; each failure of the update at start shows at its
/// place; a read that finds the same state shows nothing again.
#[test]
fn the_failures_of_the_state_show_once_through_the_error_display() {
    let mut app = TestAppContext::single();
    let host: Host = Arc::new(Mutex::new(Err(
        "installed.json: format must be 3".to_string()
    )));
    let (shell, cx) = open(&mut app, host.clone());
    reread(&shell, cx);
    assert_eq!(
        errors(&shell, cx),
        ["core.plugins: 플러그인 상태를 읽지 못했습니다: installed.json: format must be 3"]
    );
    assert_eq!(
        (
            &plugins(&shell, cx)["error"],
            &plugins(&shell, cx)["plugins"]
        ),
        (&json!("installed.json: format must be 3"), &json!([]))
    );

    let mut answer = state(
        json!({"beta": installed("1.0.0", false, json!({}))}),
        json!({"error": "index.json: not found"}),
    );
    answer["startUpdate"] =
        json!([{"where": "plugin update beta", "text": "the host is shutting down"}]);
    *host.lock().expect("the host") = Ok(answer);
    reread(&shell, cx);
    reread(&shell, cx);
    assert_eq!(
        errors(&shell, cx)[1..],
        [
            "core.plugins: 레지스트리를 읽지 못했습니다: index.json: not found",
            "plugin update beta: the host is shutting down"
        ]
    );
    let value = plugins(&shell, cx);
    assert_eq!(value["error"], json!("index.json: not found"));
    assert_eq!(value["plugins"][0]["state"], json!("disabled"));
}

/// manifest returns a plugin.json of the plugin id with a view surface and the members members.
fn manifest(id: &str, members: Value) -> Value {
    let mut manifest = json!({"id": id, "name": format!("Name {id}"), "description": format!("About {id}."), "maker": "soksak",
        "mark": "N", "icon": "<path d=\"M2 2h12\"/>", "surface": {"composition": {"kind": "view", "page": "index.html"}}});
    for (key, value) in members.as_object().expect("the members") {
        manifest[key] = value.clone();
    }
    manifest
}

/// document returns the installed plugins document of entries `(id, manifest)`, each of version 1.0.0 and the package `@x/<id>`.
fn document(entries: Vec<(&str, Value)>) -> Value {
    json!({"plugins": entries.into_iter().map(|(id, manifest)| json!({
        "id": id, "package": format!("@x/{id}"), "version": "1.0.0", "folder": format!("/plugins/{id}/1.0.0"), "manifest": manifest,
    })).collect::<Vec<_>>()})
}

/// A refused manifest leaves its plugin out with its reason instead of failing the start, and a plugin whose required category no
/// loaded plugin serves is not loaded, also when the plugin that would serve it is itself left out for its requirement; the window
/// shows each refusal through the error display, starts the other plugins, and `core.plugins` reports the states `refused` and
/// `requires`, neither of which sets `reload`.
#[test]
fn a_refused_manifest_and_a_missing_category_leave_their_plugin_out() {
    let mut viewer = manifest(
        "viewer",
        json!({"categories": ["web"], "requires": ["terminal"]}),
    );
    viewer["surface"]["params"] =
        json!({"type": "object", "properties": {"url": {"type": "string"}}});
    let mut broken = manifest("broken", json!({}));
    broken
        .as_object_mut()
        .expect("the manifest")
        .remove("maker");
    let accepted = accept(&document(vec![
        ("broken", broken),
        ("chain", manifest("chain", json!({"requires": ["web"]}))),
        ("notes", manifest("notes", json!({}))),
        ("viewer", viewer),
    ]))
    .expect("the accepted plugins");
    let model = Model::accepted("main", &environment(), accepted).expect("the model of the window");
    assert_eq!(
        model
            .plugins
            .iter()
            .map(|plugin| plugin.id.as_str())
            .collect::<Vec<_>>(),
        ["notes"]
    );
    let host: Host = Arc::new(Mutex::new(Ok(state(
        Value::from_iter(
            ["broken", "chain", "notes", "viewer"]
                .map(|id| (id.to_string(), installed("1.0.0", true, json!({})))),
        ),
        Value::Null,
    ))));
    let mut app = TestAppContext::single();
    let (shell, cx) = open_model(&mut app, host, model);
    assert_eq!(
        errors(&shell, cx),
        [
            "installed plugin broken 1.0.0 (@x/broken): plugin broken: maker is required",
            "installed plugin chain: plugin chain requires a web plugin, and no loaded plugin is one",
            "installed plugin viewer: plugin viewer requires a terminal plugin, and no loaded plugin is one",
        ]
    );
    let value = plugins(&shell, cx);
    let states: Vec<(&Value, &Value)> = value["plugins"]
        .as_array()
        .expect("the plugins")
        .iter()
        .map(|row| (&row["id"], &row["state"]))
        .collect();
    assert_eq!(
        states,
        [
            (&json!("broken"), &json!("refused")),
            (&json!("chain"), &json!("requires")),
            (&json!("notes"), &json!("loaded")),
            (&json!("viewer"), &json!("requires")),
        ]
    );
    assert_eq!(value["reload"], json!(false));
}

/// An installed plugins document that names the error of an installation that cannot be read starts the window with no plugin and
/// shows `installed plugins: <error>`; an entry without a text id is refused without a plugin, two accepted plugins of one id fail
/// the start, and a document of another form fails it.
#[test]
fn the_installed_plugins_document_is_accepted_or_refused_by_its_form() {
    let accepted = accept(&json!({"error": "installed.json: format must be 3"}))
        .expect("the accepted plugins");
    assert_eq!(
        (accepted.entries.len(), accepted.errors),
        (
            0,
            vec![(
                "installed plugins".to_string(),
                "installed.json: format must be 3".to_string()
            )]
        )
    );
    let accepted = accept(
        &json!({"plugins": [{"id": 7, "package": "@x/seven", "version": "1.0.0", "manifest": {}}]}),
    )
    .expect("the accepted plugins");
    assert_eq!(
        accepted.errors,
        [(
            "installed plugins".to_string(),
            "the id of an entry is 7, not a plugin id".to_string()
        )]
    );
    let notes = manifest("notes", json!({}));
    assert_eq!(
        accept(&document(vec![("notes", notes.clone()), ("notes", notes)])).map(drop),
        Err("installed plugins: two plugins have the id notes".to_string())
    );
    assert_eq!(
        accept(&json!([])).map(drop),
        Err("installed plugins: the document is [], not {plugins} or {error}".to_string())
    );
}
