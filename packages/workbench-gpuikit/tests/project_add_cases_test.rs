//! The shared cases of a folder that the project home adds as a project (`docs/spec/cases/project-add.json`,
//! [project folder](../../../docs/spec/projects.md#project-folder)) run against the gpuikit shell: each case is one named test that
//! runs `core.home.add` in a window whose projects use the colors of the case, and reads the name that the save dialog suggests and
//! the project that the shell stores through `workspace add`: its color and the layout of its first space.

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
use soksak_host::{
    arguments::decode, file_place::FolderSaveRequest, projects::CreateProject, windows, workspace,
};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    shell::{Model, Project, Shell},
};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "project-add.json";
    let lists = [
        List {
            name: "colors",
            fields: &["used", "color"],
        },
        List {
            name: "openColors",
            fields: &["color", "opened", "error"],
        },
    ];
    let trials = match load(path, &lists, &["environment", "layout", "suggestedName"]) {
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
                        let case = &file.cases[index];
                        match case.list.as_str() {
                            "openColors" => open_color(&file, case),
                            _ => layout_and_color(&file, case),
                        }
                        .map_err(Failed::from)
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
/// of the system dark, answers a folder with its root and an identity, notes the argument of each save dialog in saves and answers it with /work/added, creates a folder with its
/// root and an identity, stores the project of a workspace add in added and answers it, gives it in the snapshot with the settings
/// of its folder, and opens it in this window.
fn host(added: Arc<Mutex<Vec<Value>>>, saves: Arc<Mutex<Vec<Value>>>) -> Calls {
    Arc::new(move |name, argument| {
        let mut stored = added.lock().map_err(|error| error.to_string())?;
        match name {
            "workspace" => decode::<workspace::Request>("request", &argument).map(drop)?,
            "projectFolder" => decode::<String>("root", &argument).map(drop)?,
            "folderSave" => decode::<FolderSaveRequest>("request", &argument).map(drop)?,
            "projectCreate" => decode::<CreateProject>("request", &argument).map(drop)?,
            "projectOpen" => decode::<windows::OpenProject>("request", &argument).map(drop)?,
            "projectShown" => decode::<windows::ProjectShown>("request", &argument).map(drop)?,
            _ => {}
        }
        match (name, argument["kind"].as_str()) {
            _ if roles::is_read(name, &argument) => Ok(roles::status()),
            ("projectFolder", _) => {
                let root = argument.as_str().unwrap_or_default();
                Ok(json!({"root": root, "identity": format!("identity of {root}")}))
            }
            ("folderSave", _) => {
                saves
                    .lock()
                    .map_err(|error| error.to_string())?
                    .push(argument);
                Ok(json!("/work/added"))
            }
            ("projectCreate", _) => {
                let root = format!(
                    "{}/{}",
                    argument["parent"].as_str().unwrap_or_default(),
                    argument["name"].as_str().unwrap_or_default()
                );
                Ok(json!({"root": root, "identity": format!("identity of {root}")}))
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
            _ => Err(format!("the add calls no host call {name} {argument}")),
        }
    })
}

/// numbered returns layout with each issued tab id replaced by tab-<n>, n counting the tabs in the order of the tree from 1.
fn numbered(layout: &Value) -> Result<Value, String> {
    fn walk(node: &Value, ids: &mut Vec<String>) {
        for kid in node["kids"].as_array().into_iter().flatten() {
            walk(&kid["node"], ids);
        }
        for tab in node["data"]["tabs"].as_array().into_iter().flatten() {
            ids.push(tab["id"].as_str().unwrap_or_default().to_string());
        }
    }
    let mut ids = Vec::new();
    walk(&layout["state"]["root"], &mut ids);
    let mut text = layout.to_string();
    for (index, id) in ids.iter().enumerate() {
        let body = id.strip_prefix("tab-").unwrap_or_default();
        let issued = body.len() == 6
            && body
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || (b'2'..=b'7').contains(&byte));
        if !issued {
            return Err(format!("the tab id {id:?} is not an issued id"));
        }
        if ids[..index].contains(id) {
            return Err(format!("the tab id {id} repeats"));
        }
        text = text.replace(&format!("\"{id}\""), &format!("\"tab-{}\"", index + 1));
    }
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

/// layout_and_color adds the folder /work/added in a window whose projects use the colors of case, and compares the suggested name
/// of the save dialog, the color and the layout of the first space of the stored project with the case and the file.
// contract: project.add.layout-and-color
fn layout_and_color(file: &CaseFile, case: &Case) -> Result<(), String> {
    let mut model = Model::declared("main", &file.shared["environment"], &[])?;
    let used = case.fields["used"]
        .as_array()
        .ok_or("the colors of the case are no list")?;
    for (index, color) in used.iter().enumerate() {
        let id = format!("p{index}");
        model.projects.push(Project {
            title: id.clone(),
            root: format!("/work/{id}"),
            pinned: false,
            record: json!({"color": color, "spaces": []}),
            settings: Map::new(),
            id,
        });
    }
    let added = Arc::new(Mutex::new(Vec::new()));
    let saves = Arc::new(Mutex::new(Vec::new()));
    let calls = host(added.clone(), saves.clone());
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let (shell, cx) = app.add_window_view({
        let binder = Rc::new(Binder::default());
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    cx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.perform("core.home.add", &json!({}), cx)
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
    if !failures.is_empty() {
        return Err(format!("the add failed: {failures:?}"));
    }
    let saves = saves.lock().map_err(|error| error.to_string())?.clone();
    let suggested = json!({"suggestedName": file.shared["suggestedName"]});
    if saves != [suggested.clone()] {
        return Err(format!(
            "the add showed the save dialogs {saves:?}, not one with {suggested}"
        ));
    }
    let added = added.lock().map_err(|error| error.to_string())?.clone();
    let [project] = added.as_slice() else {
        return Err(format!("the shell added {added:?}, not one project"));
    };
    if project["root"] != "/work/added" || project["color"] != case.fields["color"] {
        return Err(format!(
            "the added project has the root {} and the color {}, not /work/added and {}",
            project["root"], project["color"], case.fields["color"]
        ));
    }
    let layout = numbered(&project["spaces"][0]["layout"])?;
    if layout != file.shared["layout"] {
        return Err(format!(
            "the layout is {layout}, not {}",
            file.shared["layout"]
        ));
    }
    Ok(())
}

/// open_color runs `core.project.open {root, color}` with the color of case, or without a color for the color null, from core, and
/// compares the color of the project that the shell stores through `workspace add` with the case, or the error of the reply with the
/// invalid params of the case and the stored projects with none.
// contract: project.open.color
fn open_color(file: &CaseFile, case: &Case) -> Result<(), String> {
    let model = Model::declared("main", &file.shared["environment"], &[])?;
    let added = Arc::new(Mutex::new(Vec::new()));
    let replies = Arc::new(Mutex::new(Vec::<Value>::new()));
    let calls: Calls = {
        let base = host(added.clone(), Arc::new(Mutex::new(Vec::new())));
        let replies = replies.clone();
        Arc::new(move |name, argument| {
            if name != "exposureReply" {
                return base(name, argument);
            }
            let text = argument.as_str().ok_or("the reply is no text")?;
            let reply = serde_json::from_str(text).map_err(|error| error.to_string())?;
            replies
                .lock()
                .map_err(|error| error.to_string())?
                .push(reply);
            Ok(Value::Null)
        })
    };
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let (shell, cx) = app.add_window_view({
        let binder = Rc::new(Binder::default());
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    let mut params = json!({"root": "/work/opened"});
    if !case.fields["color"].is_null() {
        params["color"] = case.fields["color"].clone();
    }
    let request = json!({"id": 1, "method": "command.run",
        "params": {"name": "core.project.open", "params": params, "caller": {"kind": "core"}}});
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.exposure_request(&request, window, cx))
    });
    redraw(cx);
    redraw(cx);
    let replies = replies.lock().map_err(|error| error.to_string())?.clone();
    let [reply] = replies.as_slice() else {
        return Err(format!("the open replied {replies:?}, not once"));
    };
    let added = added.lock().map_err(|error| error.to_string())?.clone();
    if let Some(error) = case.fields["error"].as_str() {
        let refusal = json!({"code": -32602, "message": error});
        let answered =
            json!({"code": reply["error"]["code"], "message": reply["error"]["message"]});
        if answered != refusal || !added.is_empty() {
            return Err(format!(
                "the open replied {reply} and added {added:?}, not the refusal {refusal} and no project"
            ));
        }
        return Ok(());
    }
    match added.as_slice() {
        [project] if reply.get("error").is_none() && project["color"] == case.fields["opened"] => {
            Ok(())
        }
        _ => Err(format!(
            "the open replied {reply} and added {added:?}, not one project of the color {}",
            case.fields["opened"]
        )),
    }
}

/// redraw runs the pending work of the window, draws the next frame and runs the work that the frame started.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}
