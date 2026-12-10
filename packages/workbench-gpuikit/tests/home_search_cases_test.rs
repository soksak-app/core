//! The shared cases of the project home search (`docs/spec/cases/home-search.json`,
//! [project home](../../../docs/spec/projects.md#project-home)) run against the home of the gpuikit shell: each case is one named
//! test that types its query into the home search and reads the rows and the line of the drawn home.

mod support;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Role, TestAppContext, VisualTestContext, base::test_support, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::answer,
    shell::{Model, Project, Shell},
};
use support::cases::{Case, CaseFile, List, load};

/// The elements of the lines that stand in place of the rows, by the name of the line in the case file.
const LINES: [(&str, &str); 3] = [
    ("path", "core.home.path"),
    ("clone", "core.home.clone"),
    ("no-results", "core.home.no-results"),
];

fn main() {
    let arguments = Arguments::from_args();
    let path = "home-search.json";
    let lists = [List {
        name: "cases",
        fields: &["query", "rows", "line"],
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
                        rows_and_line(&file, &file.cases[index]).map_err(Failed::from)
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
        .ok_or("home-search.json: projects is not a list")?;
    listed
        .iter()
        .map(|project| {
            let text = |member: &str| {
                project[member]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("home-search.json: {member} of {project} is no text"))
            };
            Ok(Project {
                id: text("id")?,
                title: text("title")?,
                root: text("root")?,
                pinned: project["pinned"].as_bool().ok_or_else(|| {
                    format!("home-search.json: pinned of {project} is no boolean")
                })?,
                record: json!({"lastOpened": project["lastOpened"], "spaces": []}),
                settings: Map::new(),
            })
        })
        .collect()
}

/// rows_and_line types the query of case into the home search of a window that holds the projects of file, and compares the ids of
/// the drawn rows in their order and the drawn line with the case.
// contract: home.search.rows-and-line
fn rows_and_line(file: &CaseFile, case: &Case) -> Result<(), String> {
    let projects = projects(file)?;
    // The home search reads no grid, so the environment declares a new space of one empty card.
    let mut model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    model.projects = projects.clone();
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    // The home search calls no host; the shell reads the appearance of the system, which the host answers dark.
    let calls: Calls = Arc::new(|name, argument| match name {
        "appearance" if argument.is_null() => Ok(json!({"mode": "dark"})),
        "appUpdateState" if argument.is_null() => {
            Ok(json!({"version": "1.0.0", "available": null}))
        }
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Err(format!("the home search calls no host: {name} {argument}")),
    });
    let (_, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(800.)));
    redraw(cx);
    let query = case.fields["query"]
        .as_str()
        .ok_or("the query of the case is no text")?;
    let typed = cx.update(|window, cx| {
        answer(
            &binder,
            "element.act",
            &json!({"name": "core.home.search", "action": "input", "value": query}),
            window,
            cx,
        )
    });
    typed.map_err(|error| format!("typing {query:?}: {error:?}"))?;
    redraw(cx);
    // The snapshots of a window come in no order, so the buttons are ordered by their place from the top of the window.
    let titles: Vec<String> = cx.update(|window, _| {
        let mut buttons: Vec<_> = test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::Button))
            .filter_map(|snapshot| {
                let top = f32::from(snapshot.bounds().origin.y);
                snapshot.label().map(|label| (top, label.to_string()))
            })
            .collect();
        buttons.sort_by(|one, other| one.0.total_cmp(&other.0));
        buttons.into_iter().map(|(_, label)| label).collect()
    });
    let rows: Vec<Value> = titles
        .iter()
        .filter_map(|title| projects.iter().find(|project| &project.title == title))
        .map(|project| json!(project.id))
        .collect();
    if Value::Array(rows.clone()) != case.fields["rows"] {
        return Err(format!(
            "the rows are {rows:?}, not {}",
            case.fields["rows"]
        ));
    }
    let drawn: Vec<&str> = LINES
        .iter()
        .filter(|(_, name)| binder.tree().iter().any(|element| element.name == *name))
        .map(|(line, _)| *line)
        .collect();
    let expected: Vec<&str> = case.fields["line"].as_str().into_iter().collect();
    if drawn != expected {
        return Err(format!("the lines {drawn:?} are drawn, not {expected:?}"));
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
