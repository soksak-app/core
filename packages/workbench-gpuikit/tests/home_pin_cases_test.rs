//! The shared cases of the pin button of the project home (`docs/spec/cases/home-pin.json`,
//! [project home](../../../docs/spec/projects.md#project-home)) run against the home of the gpuikit shell: each case is one named
//! test that presses the pin button of the row of each project of its presses through the binder and compares the pinned projects,
//! the rows of the home and the store writes with the case.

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
use soksak_host::{arguments::decode, workspace};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::answer,
    shell::{Model, Project, Shell},
};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "home-pin.json";
    let lists = [List {
        name: "cases",
        fields: &["presses", "pinned", "rows"],
    }];
    let trials = match load(path, &lists, &["projects"]) {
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
                        presses(&file, &file.cases[index]).map_err(Failed::from)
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

/// projects returns the projects of the case file, each with its id, name, path, pin and last-opened time.
fn projects(file: &CaseFile) -> Result<Vec<Project>, String> {
    let listed = file.shared["projects"]
        .as_array()
        .ok_or("home-pin.json: projects is not a list")?;
    listed
        .iter()
        .map(|project| {
            let text = |member: &str| {
                project[member]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("home-pin.json: {member} of {project} is no text"))
            };
            Ok(Project {
                id: text("id")?,
                title: text("title")?,
                root: text("root")?,
                pinned: project["pinned"]
                    .as_bool()
                    .ok_or_else(|| format!("home-pin.json: pinned of {project} is no boolean"))?,
                record: json!({"lastOpened": project["lastOpened"], "spaces": []}),
                settings: Map::new(),
            })
        })
        .collect()
}

/// host returns the calls of a host that answers the appearance of the system dark and stores each `workspace patch`, which it
/// records in writes, and answers the folder check of each project as a readable folder; the pin calls no other host call.
fn host(writes: Arc<Mutex<Vec<Value>>>) -> Calls {
    Arc::new(
        move |name, argument| match (name, argument["kind"].as_str()) {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            ("pluginsState" | "sidecarsOutdated", _) => {
                plugin_state::answer(name).ok_or_else(|| format!("no answer of {name}"))
            }
            ("appearance", _) if argument.is_null() => Ok(json!({"mode": "dark"})),
            ("appUpdateState", _) if argument.is_null() => {
                Ok(json!({"version": "1.0.0", "available": null}))
            }
            // The home checks the folder of each project, which is readable.
            ("projectFolder", _) => Ok(json!({"root": argument, "identity": "1:1"})),
            // The tab state store that the window reads when it opens is empty.
            ("workspace", Some("tabState")) => Ok(Value::Null),
            ("workspace", Some("patch")) => {
                decode::<workspace::Request>("request", &argument)?;
                writes.lock().expect("the writes").push(argument);
                Ok(Value::Null)
            }
            // The event writer of the workbench delivers its batches through log, which the host answers with null.
            // The host holds the theme that the workbench sends before a placement and answers null.
            ("setTheme", _) => Ok(Value::Null),
            ("log", _) => Ok(Value::Null),
            _ => Err(format!("the pin calls no host call {name} {argument}")),
        },
    )
}

/// presses shows the home of a window that holds the projects of file, presses the pin button of the row of each project of the
/// presses of case through the binder, and compares the pinned projects, the rows of the home and the store writes with case.
// contract: home.pin.presses
fn presses(file: &CaseFile, case: &Case) -> Result<(), String> {
    // The pin reads no grid, so the environment declares a new space of one empty card.
    let mut model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    model.projects = projects(file)?;
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let writes = Arc::new(Mutex::new(Vec::new()));
    let calls = host(writes.clone());
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    let presses = case.fields["presses"]
        .as_array()
        .ok_or("the presses of the case are not a list")?;
    let mut want = Vec::new();
    for id in presses {
        let id = id.as_str().ok_or("a press of the case is no project id")?;
        let (index, pinned) = cx.update(|_, cx| {
            let model = shell.read(cx).model();
            let index = model.matching().iter().position(|project| project.id == id);
            (index, model.project(id).map(|project| project.pinned))
        });
        let (Some(index), Some(pinned)) = (index, pinned) else {
            return Err(format!("the home shows no row of {id}"));
        };
        let pressed = cx.update(|window, cx| {
            answer(
                &binder,
                "element.act",
                &json!({"name": "core.home.pin", "index": index, "action": "click"}),
                window,
                cx,
            )
        });
        pressed.map_err(|error| format!("pressing the pin of {id}: {error:?}"))?;
        redraw(cx);
        want.push(json!({"kind": "patch", "id": id, "patch": {"pinned": !pinned}}));
    }
    let (pinned, rows, failures) = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        let mut pinned: Vec<String> = model
            .projects
            .iter()
            .filter(|project| project.pinned)
            .map(|project| project.id.clone())
            .collect();
        pinned.sort();
        let rows: Vec<String> = model
            .matching()
            .iter()
            .map(|project| project.id.clone())
            .collect();
        let failures: Vec<String> = model
            .failures
            .iter()
            .map(|failure| failure.text.clone())
            .collect();
        (pinned, rows, failures)
    });
    if !failures.is_empty() {
        return Err(format!("the window showed {failures:?}"));
    }
    if json!(pinned) != case.fields["pinned"] || json!(rows) != case.fields["rows"] {
        return Err(format!(
            "the pinned projects are {pinned:?} and the rows {rows:?}, not {} and {}",
            case.fields["pinned"], case.fields["rows"]
        ));
    }
    let written = writes.lock().expect("the writes").clone();
    if written != want {
        return Err(format!("the pin wrote {written:?}, not {want:?}"));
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
