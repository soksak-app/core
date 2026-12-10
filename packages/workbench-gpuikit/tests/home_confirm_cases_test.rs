//! The shared cases of the removal confirm state of the project home (`docs/spec/cases/home-confirm.json`,
//! [project home](../../../docs/spec/projects.md#project-home)) run against the home of the gpuikit shell: each case is one named
//! test that runs `core.home.confirm` with the parameters of each step and compares the row that shows the confirm state and the
//! rows of the home with the case.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{TestAppContext, VisualTestContext, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "home-confirm.json";
    let lists = [List {
        name: "cases",
        fields: &["steps", "confirming"],
    }];
    let trials = match load(path, &lists, &["projects", "rows"]) {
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
                        ask_and_no(&file, &file.cases[index]).map_err(Failed::from)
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
        .ok_or("home-confirm.json: projects is not a list")?;
    listed
        .iter()
        .map(|project| {
            let text = |member: &str| {
                project[member]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("home-confirm.json: {member} of {project} is no text"))
            };
            Ok(Project {
                id: text("id")?,
                title: text("title")?,
                root: text("root")?,
                pinned: project["pinned"].as_bool().ok_or_else(|| {
                    format!("home-confirm.json: pinned of {project} is no boolean")
                })?,
                record: json!({"lastOpened": project["lastOpened"], "spaces": []}),
                settings: Map::new(),
            })
        })
        .collect()
}

/// host returns the calls of a host that answers the appearance of the system dark and the folder check of each project as a readable
/// folder; the answers ask and no call no other host call.
fn host() -> Calls {
    Arc::new(|name, argument| match name {
        _ if roles::is_read(name, &argument) => Ok(roles::status()),
        "pluginsState" | "sidecarsOutdated" => {
            plugin_state::answer(name).ok_or_else(|| format!("no answer of {name}"))
        }
        "appearance" if argument.is_null() => Ok(json!({"mode": "dark"})),
        "appUpdateState" if argument.is_null() => {
            Ok(json!({"version": "1.0.0", "available": null}))
        }
        // The home checks the folder of each project, which is readable.
        "projectFolder" => Ok(json!({"root": argument, "identity": "1:1"})),
        // The event writer of the workbench delivers its batches through log, which the host answers with null.
        // The host holds the theme that the workbench sends before a placement and answers null.
        "setTheme" => Ok(Value::Null),
        "log" => Ok(Value::Null),
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Err(format!(
            "the confirm state calls no host call {name} {argument}"
        )),
    })
}

/// ask_and_no shows the home of a window that holds the projects of file, runs `core.home.confirm` with the parameters of each step
/// of case, and compares the row in the confirm state, the drawn buttons of that state and the rows of the home with case.
// contract: home.confirm.ask-and-no
fn ask_and_no(file: &CaseFile, case: &Case) -> Result<(), String> {
    // The confirm state reads no grid, so the environment declares a new space of one empty card.
    let mut model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    model.projects = projects(file)?;
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let calls = host();
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    let steps = case.fields["steps"]
        .as_array()
        .ok_or("the steps of the case are not a list")?;
    for params in steps {
        cx.update(|_, cx| {
            shell.update(cx, |shell, cx| {
                shell.perform("core.home.confirm", params, cx)
            })
        });
        redraw(cx);
    }
    let (confirming, rows, failures) = cx.update(|_, cx| {
        let model = shell.read(cx).model();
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
        (model.confirming.clone(), rows, failures)
    });
    let expected = case.fields["confirming"].as_str();
    if !failures.is_empty() || confirming.as_deref() != expected {
        return Err(format!(
            "the row {confirming:?} shows the confirm state and the window showed {failures:?}, not {expected:?}"
        ));
    }
    if json!(rows) != file.shared["rows"] {
        return Err(format!(
            "the home shows the rows {rows:?}, not {}",
            file.shared["rows"]
        ));
    }
    // A row in the confirm state draws the cancel and remove buttons in place of its × button.
    let count = |name: &str| {
        binder
            .tree()
            .iter()
            .filter(|element| element.name == name)
            .count()
    };
    let drawn = (count("core.home.confirm"), count("core.home.remove-ask"));
    let want = match expected {
        Some(_) => (2, rows.len() - 1),
        None => (0, rows.len()),
    };
    if drawn != want {
        return Err(format!(
            "the home draws {} confirm buttons and {} remove buttons, not {} and {}",
            drawn.0, drawn.1, want.0, want.1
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
