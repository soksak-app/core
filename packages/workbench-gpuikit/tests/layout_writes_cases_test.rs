//! The shared cases of the layout writes (`docs/spec/cases/layout-writes.json`,
//! [persistence](../../../docs/spec/projects.md#persistence)) run against the gpuikit shell: the cases run in order on one window,
//! so each case is one named test that runs the commands of the cases before it and its own command, each as an element of the
//! window runs it, and compares the record that the host stores through `workspace {kind: patch}` with the values of the case.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{TestAppContext, VisualTestContext, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};
use support::cases::{CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "layout-writes.json";
    let lists = [List {
        name: "cases",
        fields: &["command", "params", "written"],
    }];
    let trials = match load(path, &lists, &["plugins", "project"]) {
        Ok(file) => {
            let file = Arc::new(file);
            (0..file.cases.len())
                .map(|index| {
                    let file = file.clone();
                    let name = format!(
                        "{path}: {}: {}",
                        file.cases[index].list, file.cases[index].name
                    );
                    Trial::test(name, move || {
                        through_the_host(&file, index).map_err(Failed::from)
                    })
                })
                .collect()
        }
        Err(error) => vec![Trial::test(path.to_string(), move || {
            Err(Failed::from(error))
        })],
    };
    libtest_mimic::run(&arguments, trials).exit();
}

/// manifests returns the manifests of the plugins of the case file, with the members of a manifest that the file does not state:
/// the id as the name, a view surface with the mark `T` for the plugin of a category and a view for each tab overlay.
fn manifests(file: &CaseFile) -> Result<Vec<Value>, String> {
    let plugins = file.shared["plugins"]
        .as_array()
        .ok_or("layout-writes.json: plugins is not a list")?;
    plugins
        .iter()
        .map(|plugin| {
            let mut manifest = plugin.clone();
            manifest["name"] = json!(text(plugin, "id")?);
            if plugin.get("categories").is_some() {
                manifest["surface"] =
                    json!({"composition": {"kind": "view", "page": "ui/index.html"}});
                manifest["mark"] = json!("T");
                manifest["icon"] = json!("<path d=\"M2 2h12\"/>");
            }
            if let Some(overlays) = manifest
                .get_mut("tabOverlays")
                .and_then(Value::as_array_mut)
            {
                for overlay in overlays {
                    let id = text(overlay, "id")?;
                    overlay["composition"] =
                        json!({"kind": "view", "page": format!("ui/{id}.html")});
                }
            }
            Ok(manifest)
        })
        .collect()
}

/// text returns the text member of value, and fails for a member that is no text.
fn text(value: &Value, member: &str) -> Result<String, String> {
    value[member]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("layout-writes.json: the {member} of {value} is no text"))
}

/// project returns the project of the case file, which the window shows.
fn project(file: &CaseFile) -> Result<Project, String> {
    let record = &file.shared["project"];
    Ok(Project {
        id: text(record, "id")?,
        title: text(record, "title")?,
        root: text(record, "root")?,
        pinned: false,
        record: record.clone(),
        settings: Map::new(),
    })
}

/// host returns the calls of a host that holds record as the stored project: a `workspace` patch of that project stores the members
/// of its patch and answers true, as the workspace store of the host library does, and the host answers the appearance of the system
/// dark.
fn host(record: Arc<Mutex<Value>>) -> Calls {
    Arc::new(move |name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "pluginsState" | "sidecarsOutdated" => {
            plugin_state::answer(name).ok_or_else(|| format!("no answer of {name}"))
        }
        "appearance" if argument.is_null() => Ok(json!({"mode": "dark"})),
        "appUpdateState" if argument.is_null() => {
            Ok(json!({"version": "1.0.0", "available": null}))
        }
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        "workspace" if argument["kind"] == "patch" => {
            let mut stored = record.lock().map_err(|error| error.to_string())?;
            if argument["id"] != stored["id"] {
                return Err(format!("Unknown project: {}", argument["id"]));
            }
            let patch = argument["patch"]
                .as_object()
                .ok_or_else(|| format!("the patch {argument} is no object"))?;
            for (member, value) in patch {
                stored[member] = value.clone();
            }
            Ok(json!(true))
        }
        // The views of the shown tabs are placed as each frame draws them, and the view of the focused card takes the keyboard.
        "compositionDeclare" | "presentSurfaces" | "surfaceFocus" => Ok(Value::Null),
        "syncSurfaces" => Ok(json!({"ticket": 1, "placements": []})),
        // The event writer of the workbench delivers its batches through log, which the host answers with null.
        // The host holds the theme that the workbench sends before a placement and answers null.
        "setTheme" => Ok(Value::Null),
        "log" => Ok(Value::Null),
        _ => Err(format!(
            "the layout writes call no host call {name} {argument}"
        )),
    })
}

/// written returns the values of the case file that the stored record holds: its active space and, for each space, the focused card,
/// the active tab of each content card and the member overlay of each tab that stores one.
fn written(record: &Value) -> Result<Value, String> {
    fn cards(node: &Value) -> Vec<&Value> {
        if node.get("data").is_some() {
            return vec![node];
        }
        if let Some(inner) = node.get("inner") {
            return cards(inner);
        }
        node["kids"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|kid| cards(&kid["node"]))
            .collect()
    }
    let mut spaces = Map::new();
    for space in record["spaces"].as_array().into_iter().flatten() {
        let layout = &space["layout"];
        let (mut active, mut overlays) = (Map::new(), Map::new());
        for card in cards(&layout["state"]["root"]) {
            let Some(tabs) = card["data"]["tabs"].as_array() else {
                continue;
            };
            active.insert(text(card, "card")?, card["data"]["activeId"].clone());
            for tab in tabs {
                if let Some(overlay) = tab.get("overlay") {
                    overlays.insert(text(tab, "id")?, overlay.clone());
                }
            }
        }
        spaces.insert(
            text(space, "id")?,
            json!({"focusedId": layout["focusedId"], "active": active, "overlays": overlays}),
        );
    }
    Ok(json!({"activeSpaceId": record["activeSpaceId"], "spaces": spaces}))
}

/// through_the_host shows the project of file in a window that loaded its plugins, runs the commands of the cases of file up to
/// index in order, each as an element of the window runs it, and compares the record that the host stores after each command with
/// the values of its case.
// contract: layout.write.through-the-host
fn through_the_host(file: &CaseFile, index: usize) -> Result<(), String> {
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "termprobe", "title": "t"}]},
    }}});
    let mut model = Model::declared("main", &environment, &manifests(file)?)?;
    let shown = project(file)?;
    let id = shown.id.clone();
    model.projects = vec![shown];
    model.open = vec![id.clone()];
    model.shown = Some(id);
    let record = Arc::new(Mutex::new(file.shared["project"].clone()));
    let calls = host(record.clone());
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    for case in &file.cases[..=index] {
        let (command, params) = (
            case.fields["command"]
                .as_str()
                .ok_or_else(|| format!("{}: the command is no text", case.name))?,
            &case.fields["params"],
        );
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, params, cx)));
        redraw(cx);
        let failures: Vec<String> = cx.update(|_, cx| {
            let model = shell.read(cx).model();
            model
                .failures
                .iter()
                .map(|failure| format!("{}: {}", failure.place, failure.text))
                .collect()
        });
        let stored = written(&*record.lock().map_err(|error| error.to_string())?)?;
        if !failures.is_empty() || stored != case.fields["written"] {
            return Err(format!(
                "{}: the host stores {stored} and the window showed {failures:?}, not {}",
                case.name, case.fields["written"]
            ));
        }
    }
    Ok(())
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}
