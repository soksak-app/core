//! The shared cases of the values of the rows of the look page (`docs/spec/cases/settings-row-values.json`,
//! [scope of a control](../../../docs/spec/settings.md#scope-of-a-control)) run against the settings tab of the gpuikit shell: each case
//! is one named test in a window that shows no project and stores the common settings of its case, whose settings tab shows the look
//! page in the common scope. The value of each row is read from the accessibility tree of the last frame: the theme from the checked
//! swatch of the swatch grid `settings-tab-themes`, a switch from its checked state and a Select from the value of its box, each
//! named by the label of its item, and a Segmented from the checked radio of its box `core.settings-tab.segmented` of the key of its
//! item; the text of a choice is the label of its declared value.

mod support;

use std::sync::Arc;

use gpui_kit::{ElementId, Role, TestAppContext, VisualTestContext, base::test_support, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    declarations::declarations,
    host_calls::Calls,
    registry::answer,
    shell::{Model, Shell},
};
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-row-values.json";
    let lists = [List {
        name: "cases",
        fields: &["common", "rows"],
    }];
    let trials = match load(path, &lists, &[]) {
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
                        shows_its_rows(&file.cases[index]).map_err(Failed::from)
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

/// host returns the calls of a host that answers the appearance of the system dark; the look page calls no other host call.
fn host() -> Calls {
    Arc::new(move |name, argument| match name {
        // The host holds the theme that the workbench sends before a placement and answers null.
        "setTheme" => Ok(Value::Null),
        "appearance" if argument.is_null() => Ok(json!({"mode": "dark"})),
        "appUpdateState" if argument.is_null() => {
            Ok(json!({"version": "1.0.0", "available": null}))
        }
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Err(format!(
            "the look page calls no host call {name} {argument}"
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

/// choice returns the declared value of item whose label, or whose value for a choice without a label, is text.
fn choice(item: &Value, text: &str) -> Result<Value, String> {
    item["values"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|choice| match &choice["label"] {
            Value::String(label) => label == text,
            _ => match &choice["value"] {
                Value::String(value) => value == text,
                value => text.parse::<Value>().ok().as_ref() == Some(value),
            },
        })
        .map(|choice| choice["value"].clone())
        .ok_or_else(|| format!("{} declares no choice {text}", item["key"]))
}

/// shown returns the value that the row of key shows in the accessibility tree snapshots of the last frame.
fn shown(snapshots: &[test_support::ElementSnapshot], key: &str) -> Result<Value, String> {
    let labeled = |role: Role, label: &str| {
        snapshots
            .iter()
            .find(|snapshot| snapshot.role() == Some(role) && snapshot.label() == Some(label))
            .ok_or_else(|| format!("no {role:?} {label} stands in the frame"))
    };
    // A radio group has no snapshot of its own, so the checked radio of a group is the radio whose path holds the id of the group.
    let checked_in = |group: &str| {
        let checked: Vec<_> = snapshots
            .iter()
            .filter(|snapshot| {
                snapshot.role() == Some(Role::RadioButton)
                    && snapshot.checked() == Some(true)
                    && snapshot
                        .path()
                        .iter()
                        .any(|id| matches!(id, ElementId::Name(name) if name == group))
            })
            .filter_map(|snapshot| snapshot.label().map(str::to_string))
            .collect();
        match checked.as_slice() {
            [label] => Ok(label.clone()),
            _ => Err(format!("the radio group {group} checks {checked:?}")),
        }
    };
    if key == "theme" {
        return checked_in("settings-tab-themes").map(Value::from);
    }
    let item = item(key)?;
    let label = item["label"].as_str().unwrap_or_default();
    match item["component"].as_str() {
        Some("Toggle") => labeled(Role::Switch, label)?
            .checked()
            .map(Value::from)
            .ok_or_else(|| format!("the switch {label} has no checked state")),
        Some("Segmented") => choice(
            &item,
            &checked_in(&format!("core.settings-tab.segmented/{key}"))?,
        ),
        Some("Select") => {
            let text = labeled(Role::ComboBox, label)?
                .value()
                .ok_or_else(|| format!("the select {label} has no value"))?
                .to_string();
            choice(&item, &text)
        }
        component => Err(format!("the row of {key} is the component {component:?}")),
    }
}

/// shows_its_rows opens the settings tab of a window that shows no project and stores the common settings of case, and compares the
/// value that the row of each key of the case shows on the look page with the case.
// contract: settings.rows.show-the-stored-value
fn shows_its_rows(case: &Case) -> Result<(), String> {
    let mut model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    model.common = case.fields["common"]
        .as_object()
        .cloned()
        .ok_or("the common settings of the case are no object")?;
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let binder = std::rc::Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, host(), window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(2000.)));
    redraw(cx);
    press(&binder, cx, "core.chrome.settings", 0)?;
    let page = cx.update(|_, cx| shell.read(cx).model().settings.page.clone());
    if page != "look" {
        return Err(format!("the settings tab opens the page {page}, not look"));
    }
    let snapshots = cx.update(|window, _| test_support::snapshots(window));
    let want = case.fields["rows"]
        .as_object()
        .ok_or("the rows of the case are no object")?;
    let mut rows = Map::new();
    for key in want.keys() {
        rows.insert(key.clone(), shown(&snapshots, key)?);
    }
    if &rows != want {
        return Err(format!(
            "the rows show {}, not {}",
            Value::Object(rows),
            Value::Object(want.clone())
        ));
    }
    Ok(())
}

/// press clicks the element of name at index in the last frame through the binder and draws the next frame.
fn press(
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
