//! The shared cases of the progress line of a clone (`docs/spec/cases/project-clone-progress.json`,
//! [project folder](../../../docs/spec/projects.md#project-folder)) run against the gpuikit shell: each case is one named test that
//! runs `core.home.clone {address}`, sends its lines as the events `project-clone {line}` of the host while the clone runs, and reads
//! the progress line that the home draws then and after the clone answered.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, base::test_support, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_host::{arguments::decode, projects, windows, workspace};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Shell},
};
use support::cases::{Case, CaseFile, List, load};

/// PROGRESS is the element of the progress line of a clone.
const PROGRESS: &str = "core.home.clone-progress";

fn main() {
    let arguments = Arguments::from_args();
    let path = "project-clone-progress.json";
    let lists = [List {
        name: "cases",
        fields: &["lines", "shown"],
    }];
    let trials = match load(path, &lists, &["address", "destination"]) {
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
                        progress_line(&file, &file.cases[index]).map_err(Failed::from)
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
/// of the system dark, chooses destination in the folder dialog, answers a clone with its target and an identity, stores the
/// project of a workspace add, answers its folder with the identity of the clone, and opens it in this window.
fn host(destination: Value) -> Calls {
    let stored = Arc::new(std::sync::Mutex::new(Vec::new()));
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

/// progress_line runs `core.home.clone` with the address of file, sends the lines of case as the events of the host before the
/// clone answers, and compares the progress line that the home draws with the case; after the clone answered, the home draws none.
// contract: project.clone.progress-line
fn progress_line(file: &CaseFile, case: &Case) -> Result<(), String> {
    let model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    let binder = Rc::new(Binder::default());
    let calls = host(file.shared["destination"].clone());
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    cx.run_until_parked();
    let address = file.shared["address"].clone();
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.home.clone", &json!({"address": address}), cx)
        })
    });
    // The clone runs on the background executor, which the test runs only when it parks, so these lines arrive while it runs.
    let lines = case.fields["lines"]
        .as_array()
        .ok_or("the lines of the case are not a list")?;
    for line in lines {
        let published = json!({"line": line});
        cx.update(|_, cx| shell.update(cx, |shell, cx| shell.clone_line(&published, cx)));
    }
    let lines: Vec<&str> = lines.iter().filter_map(Value::as_str).collect();
    let shown = drawn(&binder, &shell, cx, &lines)?;
    let want = case.fields["shown"].as_str();
    if shown.as_deref() != want {
        return Err(format!(
            "the home draws the progress line {shown:?} while the clone runs, not {want:?}"
        ));
    }
    cx.run_until_parked();
    let after = drawn(&binder, &shell, cx, &lines)?;
    if after.is_some() {
        return Err(format!(
            "the home draws the progress line {after:?} after the clone answered"
        ));
    }
    Ok(())
}

/// drawn draws a frame of the home without running the pending work of the window, and returns the line of lines that its progress
/// line shows, or None when it draws none. A frame with an error of the window, more than one progress line, or a progress line
/// that shows no one line of lines fails.
fn drawn(
    binder: &Binder,
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    lines: &[&str],
) -> Result<Option<String>, String> {
    let failures: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| failure.text.clone())
            .collect()
    });
    if !failures.is_empty() {
        return Err(format!("the window shows the errors {failures:?}"));
    }
    let texts: Vec<String> = cx.update(|window, cx| {
        // The text of a window is kept from frame to frame, so the frame starts without the text of the frames before it.
        test_support::begin_frame(window);
        window.refresh();
        window.draw(cx).clear(cx);
        test_support::texts(window)
            .into_iter()
            .map(|snapshot| snapshot.text().to_string())
            .collect()
    });
    let elements = binder
        .tree()
        .iter()
        .filter(|element| element.name == PROGRESS)
        .count();
    match elements {
        0 => Ok(None),
        1 => {
            let shown: Vec<&str> = lines
                .iter()
                .copied()
                .filter(|line| texts.iter().any(|text| text == line))
                .collect();
            match shown[..] {
                [line] => Ok(Some(line.to_string())),
                _ => Err(format!(
                    "the element {PROGRESS} draws the lines {shown:?} of {lines:?}, not one"
                )),
            }
        }
        count => Err(format!("the home draws {count} elements {PROGRESS}")),
    }
}
