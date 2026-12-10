//! The shared cases of the selected row of the project home (`docs/spec/cases/home-select.json`,
//! [project home](../../../docs/spec/projects.md#project-home)) run against the home of the gpuikit shell: each case is one named
//! test that moves the selection by its steps before, searches its query, moves the selection by its steps and opens the selected
//! row with `core.home.open` without a project.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{TestAppContext, VisualTestContext, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_host::{arguments::decode, windows, workspace};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "home-select.json";
    let lists = [List {
        name: "cases",
        fields: &["before", "query", "steps", "selected"],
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
                        steps_and_open(&file, &file.cases[index]).map_err(Failed::from)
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
        .ok_or("home-select.json: projects is not a list")?;
    listed
        .iter()
        .map(|project| {
            let text = |member: &str| {
                project[member]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("home-select.json: {member} of {project} is no text"))
            };
            Ok(Project {
                id: text("id")?,
                title: text("title")?,
                root: text("root")?,
                pinned: project["pinned"].as_bool().ok_or_else(|| {
                    format!("home-select.json: pinned of {project} is no boolean")
                })?,
                record: json!({"identity": "1:1", "lastOpened": project["lastOpened"], "spaces": []}),
                settings: Map::new(),
            })
        })
        .collect()
}

/// host returns the calls of a host that decodes each argument with the request types of the host library, answers the appearance
/// of the system dark, answers the folder check of each project as a readable folder, opens each project in this window and stores
/// its open time.
fn host() -> Calls {
    Arc::new(|name, argument| {
        match name {
            "workspace" => decode::<workspace::Request>("request", &argument).map(drop)?,
            "projectOpen" => decode::<windows::OpenProject>("request", &argument).map(drop)?,
            "projectShown" => decode::<windows::ProjectShown>("request", &argument).map(drop)?,
            _ => {}
        }
        match (name, argument["kind"].as_str()) {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            ("pluginsState" | "sidecarsOutdated", _) => {
                plugin_state::answer(name).ok_or_else(|| format!("no answer of {name}"))
            }
            ("appearance", _) if argument.is_null() => Ok(json!({"mode": "dark"})),
            ("appUpdateState", _) if argument.is_null() => {
                Ok(json!({"version": "1.0.0", "available": null}))
            }
            ("projectOpen", _) => Ok(json!({"local": true, "staged": true})),
            // The home checks the folder of each project, which is readable.
            ("projectFolder", _) => Ok(json!({"root": argument, "identity": "1:1"})),
            // The tab state store that the window reads when it opens is empty.
            ("workspace", Some("tabState")) => Ok(Value::Null),
            ("projectShown", _) | ("workspace", Some("patch")) => Ok(Value::Null),
            // The event writer of the workbench delivers its batches through log, which the host answers with null.
            // The host holds the theme that the workbench sends before a placement and answers null.
            ("setTheme", _) => Ok(Value::Null),
            ("log", _) => Ok(Value::Null),
            _ => Err(format!(
                "the selection calls no host call {name} {argument}"
            )),
        }
    })
}

/// steps_and_open runs `core.home.select` with each step of `before` of case in the home of a window that holds the projects of
/// file, searches the query of case, runs `core.home.select` with each step of `steps` of case and then `core.home.open` without a
/// project, and compares the project that the window then shows with the selected row of case.
// contract: home.select.steps-and-open
fn steps_and_open(file: &CaseFile, case: &Case) -> Result<(), String> {
    // The selection reads no grid, so the environment declares a new space of one empty card.
    let mut model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    model.projects = projects(file)?;
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let calls = host();
    let (shell, cx) = app.add_window_view({
        let binder = Rc::new(Binder::default());
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    let before = case.fields["before"]
        .as_array()
        .ok_or("the steps before the search of the case are not a list")?;
    let steps = case.fields["steps"]
        .as_array()
        .ok_or("the steps of the case are not a list")?;
    let mut commands: Vec<(&str, Value)> = before
        .iter()
        .map(|step| ("core.home.select", json!({"step": step})))
        .collect();
    commands.push(("core.home.search", json!({"query": case.fields["query"]})));
    commands.extend(
        steps
            .iter()
            .map(|step| ("core.home.select", json!({"step": step}))),
    );
    commands.push(("core.home.open", json!({})));
    for (command, params) in commands {
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.perform(command, &params, cx)));
        redraw(cx);
    }
    let (shown, failures) = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        let failures: Vec<String> = model
            .failures
            .iter()
            .map(|failure| failure.text.clone())
            .collect();
        (model.shown.clone(), failures)
    });
    let selected = case.fields["selected"].as_str();
    if !failures.is_empty() || shown.as_deref() != selected {
        return Err(format!(
            "the window shows {shown:?} and showed {failures:?}, not {selected:?}"
        ));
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
