//! The shared cases of the clone of a git address that the project home imports (`docs/spec/cases/project-clone.json`,
//! [project folder](../../../docs/spec/projects.md#project-folder)) run against the gpuikit shell: each case is one named test that
//! runs `core.home.clone {address}` while the folder dialog of the host chooses the destination of the file, and reads the clone
//! that the shell asks of the host or the error that it shows.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{TestAppContext, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_host::{arguments::decode, projects, windows, workspace};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Shell},
};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "project-clone.json";
    let lists = [List {
        name: "addresses",
        fields: &["address", "target", "error"],
    }];
    let trials = match load(path, &lists, &["destination"]) {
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
                        target_and_refusal(&file, &file.cases[index]).map_err(Failed::from)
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

/// host returns the calls of a host that decodes each argument with the request types of the host library, answers the appearance
/// of the system dark, chooses destination in
/// the folder dialog, keeps the argument of each `projectClone` in clones and answers the target with an identity, stores the
/// project of a workspace add, answers its folder with the identity of the clone, and opens it in this window.
fn host(destination: Value, clones: Arc<Mutex<Vec<Value>>>) -> Calls {
    let stored = Arc::new(Mutex::new(Vec::new()));
    Arc::new(move |name, argument| {
        match name {
            "workspace" => decode::<workspace::Request>("request", &argument).map(drop)?,
            "projectClone" => decode::<projects::CloneProject>("request", &argument).map(drop)?,
            "projectOpen" => decode::<windows::OpenProject>("request", &argument).map(drop)?,
            "projectShown" => decode::<windows::ProjectShown>("request", &argument).map(drop)?,
            _ => {}
        }
        let mut stored = stored.lock().map_err(|error| error.to_string())?;
        match (name, argument["kind"].as_str()) {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            ("folderChoose", _) => Ok(destination.clone()),
            ("projectClone", _) => {
                clones
                    .lock()
                    .map_err(|error| error.to_string())?
                    .push(argument.clone());
                Ok(json!({"root": argument["target"], "identity": "identity of the clone"}))
            }
            ("projectFolder", _) => {
                Ok(json!({"root": argument, "identity": "identity of the clone"}))
            }
            // The tab state store that the window reads when it opens is empty.
            ("workspace", Some("tabState")) => Ok(Value::Null),
            ("workspace", Some("add")) => {
                stored.push(argument["project"].clone());
                Ok(argument["project"].clone())
            }
            ("workspace", Some("snapshot")) => Ok(json!({"projects": *stored, "common": {}})),
            ("workspace", Some("patch")) | ("projectShown", _) => Ok(Value::Null),
            ("pluginsState" | "sidecarsOutdated", _) => {
                plugin_state::answer(name).ok_or_else(|| format!("no answer of {name}"))
            }
            ("appearance", _) if argument.is_null() => Ok(json!({"mode": "dark"})),
            ("appUpdateState", _) if argument.is_null() => {
                Ok(json!({"version": "1.0.0", "available": null}))
            }
            ("projectOpen", _) => Ok(json!({"local": true, "staged": true})),
            // The event writer of the workbench delivers its batches through log, which the host answers with null.
            // The host holds the theme that the workbench sends before a placement and answers null.
            ("setTheme", _) => Ok(Value::Null),
            ("log", _) => Ok(Value::Null),
            _ => Err(format!("the clone calls no host call {name} {argument}")),
        }
    })
}

/// target_and_refusal runs `core.home.clone` with the address of case while the folder dialog chooses the destination of file, and
/// compares the clone that the shell asks of the host, or the error that it shows, with the case.
// contract: project.clone.target-and-refusals
fn target_and_refusal(file: &CaseFile, case: &Case) -> Result<(), String> {
    let model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    let clones = Arc::new(Mutex::new(Vec::new()));
    let calls = host(file.shared["destination"].clone(), clones.clone());
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let (shell, cx) = app.add_window_view({
        let binder = Rc::new(Binder::default());
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    let address = case.fields["address"].clone();
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.home.clone", &json!({"address": address}), cx)
        })
    });
    cx.run_until_parked();
    let failures: Vec<String> = cx.update(|_, cx| {
        let model = shell.read(cx).model();
        model
            .failures
            .iter()
            .map(|failure| failure.text.clone())
            .collect()
    });
    let clones = clones.lock().map_err(|error| error.to_string())?.clone();
    let trimmed = address.as_str().map(str::trim).unwrap_or_default();
    match (case.fields.get("target"), case.fields.get("error")) {
        (Some(target), None) => {
            let want = [json!({"address": trimmed, "target": target})];
            if !failures.is_empty() || clones != want {
                return Err(format!(
                    "the clone ran {clones:?} and showed {failures:?}, not {want:?}"
                ));
            }
        }
        (None, Some(error)) => {
            if !clones.is_empty() || failures != [error.as_str().unwrap_or_default()] {
                return Err(format!(
                    "the clone ran {clones:?} and showed {failures:?}, not only the error {error}"
                ));
            }
        }
        _ => {
            return Err(format!(
                "the case {} has neither one target nor one error",
                case.name
            ));
        }
    }
    Ok(())
}
