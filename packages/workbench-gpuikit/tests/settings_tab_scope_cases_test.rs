//! The shared cases of the scope of the settings tab (`docs/spec/cases/settings-tab-scope.json`,
//! [page head](../../../docs/spec/settings.md#page-head), [scope of a control](../../../docs/spec/settings.md#scope-of-a-control))
//! run against the settings tab of the gpuikit shell: each case is one named test in a window that stores the common settings of the
//! file and shows its project with the overrides of the file, whose settings tab shows the look page. The test presses the segment of
//! the scope of the case in the scope control, reads the segments, the folder caption, the value and the disabled state of each row
//! from the last frame as `settings_row_values_cases_test` reads them, reads the scope marks of the rows from the elements of the last
//! frame, presses each mark of the case that takes a press and each control of the case through the binder, and compares the write
//! that the host receives, or the scope that the tab shows, with the command and the params of the case.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{
    Bounds, ElementId, Pixels, Role, TestAppContext, VisualTestContext, base::test_support, size,
};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    commands::ModelCommand,
    declarations::declarations,
    host_calls::Calls,
    registry::answer,
    shell::{Model, Project, Shell},
};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-tab-scope.json";
    let lists = [List {
        name: "cases",
        fields: &["scope", "folder", "rows", "disabled", "marks", "presses"],
    }];
    let trials = match load(
        path,
        &lists,
        &["project", "common", "overrides", "segments", "refusal"],
    ) {
        Ok(file) => {
            let file = Arc::new(file);
            let refusal = {
                let file = file.clone();
                Trial::test(format!("{path}: refusal"), move || {
                    refused(&file).map_err(Failed::from)
                })
            };
            (0..file.cases.len())
                .map(|index| {
                    let file = file.clone();
                    let name = format!(
                        "{path}: {}: {}",
                        file.cases[index].list, file.cases[index].name
                    );
                    Trial::test(name, move || {
                        in_its_scope(&file, &file.cases[index]).map_err(Failed::from)
                    })
                })
                .chain([refusal])
                .collect()
        }
        Err(error) => vec![Trial::test(path.to_string(), move || {
            Err(Failed::from(error))
        })],
    };
    libtest_mimic::run(&arguments, trials).exit();
}

/// host returns the calls of a host that answers the appearance of the system dark and records the argument of each `workspace`
/// call, the write of a setting, in writes, answering true.
fn host(writes: Arc<Mutex<Vec<Value>>>) -> Calls {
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
        "workspace" => {
            writes
                .lock()
                .map_err(|error| error.to_string())?
                .push(argument.clone());
            Ok(json!(true))
        }
        // The event writer of the workbench delivers its batches through log, which the host answers with null.
        // The host holds the theme that the workbench sends before a placement and answers null.
        "setTheme" => Ok(Value::Null),
        "log" => Ok(Value::Null),
        _ => Err(format!(
            "the settings tab calls no host call {name} {argument}"
        )),
    })
}

/// item returns the declared item of the look page whose key is key.
fn item(key: &str) -> Result<Value, String> {
    declarations()
        .settings_pages()
        .iter()
        .filter(|page| page["id"] == "look")
        .flat_map(|page| page["sections"].as_array().into_iter().flatten())
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
        .find(|item| item["key"] == key)
        .cloned()
        .ok_or_else(|| format!("the look page declares no item {key}"))
}

/// label returns the text that the control of item shows for the declared value value: its label, or the value for a choice
/// without a label.
fn label(item: &Value, value: &Value) -> Result<String, String> {
    let choice = item["values"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|choice| &choice["value"] == value)
        .ok_or_else(|| format!("{} declares no choice {value}", item["key"]))?;
    Ok(match (&choice["label"], value) {
        (Value::String(label), _) => label.clone(),
        (_, Value::String(value)) => value.clone(),
        (_, value) => value.to_string(),
    })
}

/// in_group returns the radios of the radio group group, whose paths hold the id of the group, as a radio group has no snapshot of
/// its own.
fn in_group<'a>(
    snapshots: &'a [test_support::ElementSnapshot],
    group: &str,
) -> Vec<&'a test_support::ElementSnapshot> {
    snapshots
        .iter()
        .filter(|snapshot| {
            snapshot.role() == Some(Role::RadioButton)
                && snapshot
                    .path()
                    .iter()
                    .any(|id| matches!(id, ElementId::Name(name) if name == group))
        })
        .collect()
}

/// control returns the snapshots of the control of the row of key: the swatches of the theme, the switch or the Select named by the
/// label of the item, or the radios of the Segmented of the key.
fn control<'a>(
    snapshots: &'a [test_support::ElementSnapshot],
    key: &str,
) -> Result<Vec<&'a test_support::ElementSnapshot>, String> {
    if key == "theme" {
        return Ok(in_group(snapshots, "settings-tab-themes"));
    }
    let item = item(key)?;
    let name = item["label"].as_str().unwrap_or_default();
    let role = match item["component"].as_str() {
        Some("Toggle") => Role::Switch,
        Some("Select") => Role::ComboBox,
        Some("Segmented") => {
            return Ok(in_group(
                snapshots,
                &format!("core.settings-tab.segmented/{key}"),
            ));
        }
        component => return Err(format!("the row of {key} is the component {component:?}")),
    };
    Ok(snapshots
        .iter()
        .filter(|snapshot| snapshot.role() == Some(role) && snapshot.label() == Some(name))
        .collect())
}

/// shown returns the value that the row of key shows: the checked swatch, the state of the switch, the value of the Select or the
/// checked radio of the Segmented, each as the declared value.
fn shown(snapshots: &[test_support::ElementSnapshot], key: &str) -> Result<Value, String> {
    let control = control(snapshots, key)?;
    let checked = || {
        let checked: Vec<&str> = control
            .iter()
            .filter(|snapshot| snapshot.checked() == Some(true))
            .filter_map(|snapshot| snapshot.label())
            .collect();
        match checked.as_slice() {
            [label] => Ok(label.to_string()),
            _ => Err(format!("the control of {key} checks {checked:?}")),
        }
    };
    if key == "theme" {
        return checked().map(Value::from);
    }
    let item = item(key)?;
    let text = match item["component"].as_str() {
        Some("Toggle") => {
            return match control.as_slice() {
                [switch] => switch
                    .checked()
                    .map(Value::from)
                    .ok_or_else(|| format!("the switch of {key} has no checked state")),
                _ => Err(format!(
                    "{} switches of {key} stand in the frame",
                    control.len()
                )),
            };
        }
        Some("Segmented") => checked()?,
        _ => match control.as_slice() {
            [select] => select
                .value()
                .ok_or_else(|| format!("the select of {key} has no value"))?
                .to_string(),
            _ => {
                return Err(format!(
                    "{} selects of {key} stand in the frame",
                    control.len()
                ));
            }
        },
    };
    item["values"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|choice| choice["value"].clone())
        .find(|value| label(&item, value).as_deref() == Ok(text.as_str()))
        .ok_or_else(|| format!("{key} declares no choice {text}"))
}

/// project returns the project of file with its overrides, which the window shows.
fn project(file: &CaseFile) -> Result<Project, String> {
    let record = &file.shared["project"];
    let member = |name: &str| {
        record[name]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("the {name} of the project of the file is no text"))
    };
    Ok(Project {
        id: "prj-alpha".to_string(),
        title: member("title")?,
        root: member("root")?,
        pinned: false,
        record: json!({"id": "prj-alpha", "title": member("title")?, "root": member("root")?}),
        settings: file.shared["overrides"]
            .as_object()
            .cloned()
            .ok_or("the overrides of the file are no object")?,
    })
}

/// refused runs `core.settings-tab.scope` with the params of the refusal of file in a model that shows the project home, where no
/// project is selected, and compares its error with the error of the refusal and the scope that the tab shows after it with the
/// common scope. A command of the gpuikit shell fails with its text and carries no code, so the code of the refusal is not compared.
// contract: settings.scope.project-needs-a-selected-project
fn refused(file: &CaseFile) -> Result<(), String> {
    let refusal = &file.shared["refusal"];
    let mut model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    model.common = file.shared["common"]
        .as_object()
        .cloned()
        .ok_or("the common settings of the file are no object")?;
    let error = refusal["error"]
        .as_str()
        .ok_or("the error of the refusal is no text")?;
    match model.run(ModelCommand::SettingsTabScope, &refusal["params"]) {
        Err(text) if text == error => {}
        other => {
            return Err(format!(
                "the project scope without a project answers {other:?}, not the error {error}"
            ));
        }
    }
    match model.settings_scope() {
        "common" => Ok(()),
        scope => Err(format!("the tab shows the scope {scope} after the refusal")),
    }
}

/// in_its_scope opens the settings tab of a window that shows the project of file, presses the segment of the scope of case and
/// compares the segments, the folder caption, the rows, the disabled rows and the write of each press with case.
// contract: settings.scope.shows-and-writes-the-shown-scope
fn in_its_scope(file: &CaseFile, case: &Case) -> Result<(), String> {
    let mut model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    model.common = file.shared["common"]
        .as_object()
        .cloned()
        .ok_or("the common settings of the file are no object")?;
    let shown_project = project(file)?;
    let id = shown_project.id.clone();
    model.projects = vec![shown_project];
    model.open = vec![id.clone()];
    model.shown = Some(id);
    let writes = Arc::new(Mutex::new(Vec::new()));
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        let calls = host(writes.clone());
        move |window, cx| Shell::new(binder, model, calls, window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(2000.)));
    redraw(cx);
    act(&binder, cx, "core.chrome.settings", 0)?;
    let scope = case.fields["scope"]
        .as_str()
        .ok_or("the scope of the case is no text")?;
    let segments: Vec<String> = file.shared["segments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|segment| segment.as_str().map(str::to_string))
        .collect();
    // The project scope first, so that a case of the common scope shows the common scope again after the project scope.
    for chosen in ["project", scope] {
        let text = match chosen {
            "common" => segments.first(),
            _ => segments.get(1),
        }
        .ok_or("the file gives no segment of each scope")?;
        let snapshots = cx.update(|window, _| test_support::snapshots(window));
        // The snapshots hold no order of layout, so the segments read from left to right.
        let mut radios = in_group(&snapshots, "core.settings-tab.segmented/scope");
        radios.sort_by(|one, other| {
            f32::from(one.bounds().origin.x).total_cmp(&f32::from(other.bounds().origin.x))
        });
        let shown: Vec<&str> = radios.iter().filter_map(|radio| radio.label()).collect();
        if shown != segments {
            return Err(format!(
                "the scope control shows {shown:?}, not {segments:?}"
            ));
        }
        let radio = radios
            .iter()
            .find(|radio| radio.label() == Some(text.as_str()))
            .ok_or_else(|| format!("no segment {text} stands in the scope control"))?;
        press(&binder, cx, radio.bounds())?;
    }
    let snapshots = cx.update(|window, _| test_support::snapshots(window));
    let folder = folder(&binder, cx);
    if folder != case.fields["folder"] {
        return Err(format!(
            "the folder caption is {folder}, not {}",
            case.fields["folder"]
        ));
    }
    let want = case.fields["rows"]
        .as_object()
        .ok_or("the rows of the case are no object")?;
    let mut rows = Map::new();
    let mut disabled = Vec::new();
    for key in want.keys() {
        rows.insert(key.clone(), shown(&snapshots, key)?);
        if control(&snapshots, key)?
            .iter()
            .all(|snapshot| snapshot.disabled() == Some(true))
        {
            disabled.push(Value::from(key.as_str()));
        }
    }
    if &rows != want {
        return Err(format!(
            "the rows show {}, not {}",
            Value::Object(rows),
            Value::Object(want.clone())
        ));
    }
    if Value::Array(disabled.clone()) != case.fields["disabled"] {
        return Err(format!(
            "the disabled rows are {disabled:?}, not {}",
            case.fields["disabled"]
        ));
    }
    let keys: Vec<&str> = want.keys().map(String::as_str).collect();
    let marks = marks(&binder, cx, &keys)?;
    let wanted: Vec<Value> = case.fields["marks"]
        .as_array()
        .ok_or("the marks of the case are no list")?
        .iter()
        .map(|mark| json!({"key": mark["key"], "name": mark["name"], "text": mark["text"]}))
        .collect();
    let shown: Vec<Value> = marks
        .iter()
        .map(|(key, name, text, _)| json!({"key": key, "name": name, "text": text}))
        .collect();
    if shown != wanted {
        return Err(format!("the scope marks are {shown:?}, not {wanted:?}"));
    }
    // The reset control and the chip take a press, and a badge takes none.
    if let Some((_, name, text, pressed)) = marks.iter().find(|(_, name, _, pressed)| {
        pressed.is_some() != (name.ends_with(".reset") || name.ends_with(".applied"))
    }) {
        return Err(format!(
            "the mark {name} {text} takes a press: {}",
            pressed.is_some()
        ));
    }
    for pressed in case.fields["presses"].as_array().into_iter().flatten() {
        let key = pressed["key"]
            .as_str()
            .ok_or("the key of a press is no text")?;
        let value = &pressed["value"];
        let expected = cx.update(|_, cx| {
            let model = shell.read(cx).model();
            match pressed["command"].as_str() {
                Some("core.settings.theme") => model.theme_change(&pressed["params"]),
                Some("core.settings.change") => model.setting_change(&pressed["params"]),
                command => Err(format!("a press runs no command {command:?}")),
            }
            .map(|change| change.request())
        })?;
        let snapshots = cx.update(|window, _| test_support::snapshots(window));
        let control = control(&snapshots, key)?;
        let target = match (key, item(key).ok().as_ref().map(|item| &item["component"])) {
            ("theme", _) => control
                .iter()
                .find(|swatch| swatch.label() == value.as_str()),
            (_, Some(component)) if component == "Segmented" => {
                let text = label(&item(key)?, value)?;
                control
                    .iter()
                    .find(|radio| radio.label() == Some(text.as_str()))
            }
            _ => control.first(),
        }
        .ok_or_else(|| format!("no control of {key} for {value} stands in the frame"))?;
        let before = writes.lock().map_err(|error| error.to_string())?.len();
        press(&binder, cx, target.bounds())?;
        let written: Vec<Value> =
            writes.lock().map_err(|error| error.to_string())?[before..].to_vec();
        if written != [expected.clone()] {
            return Err(format!(
                "pressing {key} {value} writes {written:?}, not {expected}"
            ));
        }
    }
    // The marks that take a press are pressed after the controls of the case, whose writes the case gives for the values before a reset.
    for mark in case.fields["marks"].as_array().into_iter().flatten() {
        let command = match mark["command"].as_str() {
            Some(command) => command,
            None => continue,
        };
        let (name, text) = (
            mark["name"].as_str().unwrap_or_default(),
            mark["text"].as_str().unwrap_or_default(),
        );
        let now = marks_of(&binder, cx)?;
        let target = now
            .iter()
            .find(|(element, shown)| element.name == name && shown == text)
            .map(|(element, _)| (element.name.clone(), element.index))
            .ok_or_else(|| format!("no mark {name} {text} stands in the frame"))?;
        match command {
            // The reset control writes the removal of the project value of its key.
            "core.settings.reset" => {
                let expected = cx.update(|_, cx| {
                    shell
                        .read(cx)
                        .model()
                        .reset_change(&mark["params"])
                        .map(|change| change.request())
                })?;
                let before = writes.lock().map_err(|error| error.to_string())?.len();
                act(&binder, cx, &target.0, target.1)?;
                let written: Vec<Value> =
                    writes.lock().map_err(|error| error.to_string())?[before..].to_vec();
                if written != [expected.clone()] {
                    return Err(format!(
                        "pressing the mark {text} writes {written:?}, not {expected}"
                    ));
                }
            }
            // The chip opens the scope of its params, and the common segment shows the common scope again for the next mark.
            "core.settings-tab.scope" => {
                act(&binder, cx, &target.0, target.1)?;
                let scope = cx.update(|_, cx| shell.read(cx).model().settings_scope());
                if json!(scope) != mark["params"]["scope"] {
                    return Err(format!(
                        "pressing the mark {text} shows the scope {scope}, not {}",
                        mark["params"]["scope"]
                    ));
                }
                let snapshots = cx.update(|window, _| test_support::snapshots(window));
                let common = in_group(&snapshots, "core.settings-tab.segmented/scope")
                    .into_iter()
                    .find(|radio| radio.label() == segments.first().map(String::as_str))
                    .ok_or("no common segment stands in the scope control")?
                    .bounds();
                press(&binder, cx, common)?;
            }
            command => return Err(format!("a mark runs no command {command}")),
        }
    }
    let failures: Vec<String> = cx.update(|_, cx| {
        shell
            .read(cx)
            .model()
            .failures
            .iter()
            .map(|failure| format!("{}: {}", failure.place, failure.text))
            .collect()
    });
    if !failures.is_empty() {
        return Err(format!("the window shows the errors {failures:?}"));
    }
    Ok(())
}

/// MARKS are the element names of the scope marks of a row ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control)).
const MARKS: [&str; 4] = [
    "core.settings-tab.override",
    "core.settings-tab.reset",
    "core.settings-tab.badge",
    "core.settings-tab.applied",
];

/// shown_text returns the text that the element of bounds shows among the snapshots and the texts of one frame: the label of the
/// control that it draws, as an icon-only control keeps its label as its name, or else each distinct text inside it, in the order of
/// the frame.
fn shown_text(
    snapshots: &[test_support::ElementSnapshot],
    texts: &[test_support::TextSnapshot],
    bounds: Bounds<Pixels>,
) -> String {
    let label = snapshots
        .iter()
        .find(|snapshot| snapshot.bounds() == bounds && snapshot.label().is_some())
        .and_then(|snapshot| snapshot.label().map(str::to_string));
    if let Some(label) = label {
        return label;
    }
    let mut shown: Vec<String> = Vec::new();
    for text in texts {
        if bounds.contains(&text.bounds().center()) && !shown.iter().any(|one| one == text.text()) {
            shown.push(text.text().to_string());
        }
    }
    shown.concat()
}

/// marks_of returns the scope marks of the last frame, each element with the text that it shows, from the top of the pane down and
/// from left to right within a line, which is the order of the page.
fn marks_of(
    binder: &Binder,
    cx: &mut VisualTestContext,
) -> Result<Vec<(soksak_workbench_gpuikit::binder::Element, String)>, String> {
    let mut elements: Vec<_> = binder
        .tree()
        .into_iter()
        .filter(|element| MARKS.contains(&element.name.as_ref()))
        .collect();
    let bounds = |element: &soksak_workbench_gpuikit::binder::Element| {
        element
            .bounds
            .ok_or_else(|| format!("the mark {} has no bounds", element.name))
    };
    for element in &elements {
        bounds(element)?;
    }
    // The marks of a line stand on its middle, whose position a mark of another height gives to the rounding of a point.
    elements.sort_by(|one, other| {
        let (one, other) = (
            one.bounds.unwrap_or_default(),
            other.bounds.unwrap_or_default(),
        );
        f32::from(one.center().y)
            .round()
            .total_cmp(&f32::from(other.center().y).round())
            .then(f32::from(one.left()).total_cmp(&f32::from(other.left())))
    });
    // The texts of a new frame, as the texts of the test platform hold the texts of each frame since the last begin of a frame.
    let (snapshots, texts) = cx.update(|window, cx| {
        test_support::begin_frame(window);
        window.draw(cx).clear(cx);
        (test_support::snapshots(window), test_support::texts(window))
    });
    let mut marks = Vec::new();
    for element in elements {
        let text = shown_text(&snapshots, &texts, bounds(&element)?);
        marks.push((element, text));
    }
    Ok(marks)
}

/// RowMark is a scope mark with the key of its row, its element name, its text and its press.
type RowMark = (
    String,
    String,
    String,
    Option<soksak_workbench_gpuikit::binder::Press>,
);

/// marks returns the scope marks of the last frame in the order of the page, each with the key of its row among keys, its element name,
/// its text and its press. A mark belongs to the lowest row whose control starts above the middle of the mark, as a mark stands in the
/// row of its setting after the control.
fn marks(
    binder: &Binder,
    cx: &mut VisualTestContext,
    keys: &[&str],
) -> Result<Vec<RowMark>, String> {
    let snapshots = cx.update(|window, _| test_support::snapshots(window));
    let mut tops: Vec<(f32, &str)> = Vec::new();
    for key in keys {
        let top = control(&snapshots, key)?
            .iter()
            .map(|snapshot| f32::from(snapshot.bounds().top()))
            .reduce(f32::min)
            .ok_or_else(|| format!("no control of {key} stands in the frame"))?;
        tops.push((top, key));
    }
    let mut marks = Vec::new();
    for (element, text) in marks_of(binder, cx)? {
        let middle = f32::from(element.bounds.unwrap_or_default().center().y);
        let key = tops
            .iter()
            .filter(|(top, _)| *top <= middle)
            .max_by(|one, other| one.0.total_cmp(&other.0))
            .map(|(_, key)| key.to_string())
            .ok_or_else(|| format!("the mark {} {text} stands above every row", element.name))?;
        marks.push((key, element.name.to_string(), text, element.press));
    }
    Ok(marks)
}

/// folder returns the text of the folder caption core.settings-tab.folder of the last frame, or null when none stands in it.
fn folder(binder: &Binder, cx: &mut VisualTestContext) -> Value {
    let Some(caption) = binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.settings-tab.folder")
        .and_then(|element| element.bounds)
    else {
        return Value::Null;
    };
    // A text can stand in the snapshots more than once, so each distinct text of the caption counts once.
    let mut shown: Vec<String> = Vec::new();
    for text in cx.update(|window, _| test_support::texts(window)) {
        if caption.contains(&text.bounds().center()) && !shown.iter().any(|one| one == text.text())
        {
            shown.push(text.text().to_string());
        }
    }
    Value::from(shown.concat())
}

/// press clicks the smallest element of the binder whose bounds hold the center of bounds, the element that draws the control of a
/// snapshot, and draws the next frame.
fn press(
    binder: &Binder,
    cx: &mut VisualTestContext,
    bounds: Bounds<Pixels>,
) -> Result<(), String> {
    let center = bounds.center();
    let element = binder
        .tree()
        .into_iter()
        .filter(|element| element.press.is_some())
        .filter(|element| element.bounds.is_some_and(|own| own.contains(&center)))
        .min_by(|one, other| {
            let area = |element: &soksak_workbench_gpuikit::binder::Element| {
                element
                    .bounds
                    .map(|own| f32::from(own.size.width) * f32::from(own.size.height))
                    .unwrap_or(f32::MAX)
            };
            area(one).total_cmp(&area(other))
        })
        .ok_or_else(|| format!("no element of the binder holds {center:?}"))?;
    act(binder, cx, &element.name, element.index)
}

/// act clicks the element of name at index in the last frame through the binder and draws the next frame.
fn act(
    binder: &Binder,
    cx: &mut VisualTestContext,
    name: &str,
    index: usize,
) -> Result<(), String> {
    cx.update(|window, cx| {
        answer(
            binder,
            "element.act",
            &json!({"name": name, "index": index, "action": "click"}),
            window,
            cx,
        )
    })
    .map_err(|error| format!("pressing {name} {index}: {error:?}"))?;
    redraw(cx);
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
