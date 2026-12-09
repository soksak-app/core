//! The shared cases of the tab of a layer as a tab of its home card in one model (`docs/spec/cases/layers.json`,
//! [layers](../../../docs/spec/plugins.md#layers)) run against the gpuikit shell, as the page and the mygo workbenches run them: each
//! case is one named test that opens a window on the layout of the case file, runs the steps of the case as the endpoint runs them,
//! and compares the tabs of the content cards of `core.grid`, the layers of `core.layers` and, when the case has them, the cards of
//! the stored form of `core.layout`. A tab of a case is named by its letter, which the window takes as its id.

mod support;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Map, Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::Changed,
    shell::{Model, Project, Shell},
};
use support::cases::{CaseFile, List, load};

// contract: layers.every-case
fn main() {
    let arguments = Arguments::from_args();
    let path = "layers.json";
    let lists = [List {
        name: "cases",
        fields: &[
            "steps",
            "grid",
            "gridLayers",
            "layers",
            "stored",
            "storedLayers",
            "memory",
        ],
    }];
    let trials = match load(path, &lists, &["plugins", "spaces", "lastCard", "start"]) {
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
                        run_the_case(&file, index).map_err(Failed::from)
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

/// SIDES are the window sidebars, which are no content cards of the cases.
const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// model returns the model of the window main that shows the project p, whose active space s1 holds the cards of `start` side by
/// side, with the plugins of `plugins`.
fn model(file: &CaseFile) -> Result<Model, String> {
    let plugins = file.shared["plugins"]
        .as_object()
        .ok_or("layers.json: plugins is not an object")?;
    let manifests: Vec<Value> = plugins
        .iter()
        .map(|(id, plugin)| {
            let mut surface = json!({
                "composition": {"kind": "view", "page": "index.html"}, "presentations": plugin["presentations"],
            });
            if plugin["unload"] == json!(true) {
                surface["unload"] = json!({"format": 1, "maxBytes": 4096});
            }
            json!({"id": id, "name": id, "mark": "P", "icon": r#"<path d="M1 1h14"/>"#, "surface": surface})
        })
        .collect();
    let start = file.shared["start"]
        .as_array()
        .ok_or("layers.json: start is not a list")?;
    let share = 1.0 / start.len() as f64;
    let kids: Vec<Value> = start
        .iter()
        .map(|card| {
            let tabs: Vec<Value> = card["tabs"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|tab| {
                    json!({"id": tab["tab"], "plugin": tab["plugin"], "title": tab["tab"], "role": null,
                        "origin": {"directory": null}})
                })
                .collect();
            json!({"share": share, "node": {"card": card["card"], "data": {"activeId": card["active"], "tabs": tabs}}})
        })
        .collect();
    let first = start
        .first()
        .map(|card| card["card"].clone())
        .unwrap_or(Value::Null);
    let spaces = file.shared["spaces"]
        .as_array()
        .ok_or("layers.json: spaces is not a list")?;
    let first_space = spaces
        .first()
        .map(|space| space["space"].clone())
        .ok_or("layers.json: spaces is empty")?;
    let mut stored = vec![json!({"id": first_space, "title": "space 1", "layout": {
        "state": {"root": {"cut": "x", "kids": kids}},
        "leader": first, "lastCard": file.shared["lastCard"], "focusedId": first,
    }})];
    for space in &spaces[1..] {
        let tab = json!({"id": space["tab"], "plugin": "plain", "title": space["tab"], "role": null, "origin": {"directory": null}});
        stored.push(json!({"id": space["space"], "title": space["space"], "layout": {
            "state": {"root": {"card": "other", "data": {"activeId": space["tab"], "tabs": [tab]}}},
            "leader": "other", "lastCard": 1, "focusedId": "other",
        }}));
    }
    let environment = json!({"workspace": {"focus": "main", "grid": {
        "root": {"card": "main", "tabs": [{"plugin": "plain", "title": "Plain"}]},
    }}});
    let mut model = Model::declared("main", &environment, &manifests)?;
    // The page opens the tab state store during its start, before any status reads it
    // ([store readiness](../../../docs/spec/plugins.md#memory-saver)).
    model.tab_states.open(&Value::Null)?;
    model.projects = vec![Project {
        id: "p".into(),
        title: "project p".into(),
        root: "/projects/p".into(),
        pinned: false,
        settings: Map::new(),
        record: json!({"activeSpaceId": first_space, "spaces": stored}),
    }];
    model.open = vec!["p".into()];
    model.shown = Some("p".into());
    Ok(model)
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
    cx.run_until_parked();
}

/// status reads the status name of the window.
fn status(shell: &Entity<Shell>, cx: &mut VisualTestContext, name: &str) -> Result<Value, String> {
    let changed: Changed = Rc::new(|_, _| {});
    cx.update(|_, cx| {
        shell.update(cx, |shell, _| {
            shell.status("status.get", &json!({"name": name}), &changed)
        })
    })
    .map_err(|refusal| format!("the status {name}: {refusal:?}"))
}

/// letter names the tab id as the cases do: a tab of the case file by its letter, which is its id, and a tab that the case opened new.
fn letter(file: &CaseFile, tab: &Value) -> Value {
    let known = file.shared["start"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|card| {
            card["tabs"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|entry| &entry["tab"])
        })
        .chain(
            file.shared["spaces"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|space| &space["tab"]),
        )
        .any(|known| known == tab);
    match known {
        true => tab.clone(),
        false => json!("new"),
    }
}

/// stored records each content card of the stored tree node as `{active, tabs}`, wherever it sits.
fn stored(node: &Value, cards: &mut Map<String, Value>) {
    if let Some(id) = node["card"].as_str() {
        let data = &node["data"];
        if data.is_null() || SIDES.contains(&id) {
            return;
        }
        let tabs: Vec<Value> = data["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|tab| json!({"tab": tab["id"], "layer": tab.get("layer").is_some()}))
            .collect();
        cards.insert(id.into(), json!({"active": data["activeId"], "tabs": tabs}));
    } else if let Some(kids) = node["kids"].as_array() {
        for kid in kids {
            stored(&kid["node"], cards);
        }
    } else if node.get("box").is_some() {
        stored(&node["inner"], cards);
    }
}

/// run_the_case opens the window of the case file, runs the steps of the case index and compares what it states.
fn run_the_case(file: &CaseFile, index: usize) -> Result<(), String> {
    let case = &file.cases[index];
    let model = model(file)?;
    let calls: Calls = Arc::new(|name, _| match name {
        "appearance" => Ok(json!({"mode": "dark"})),
        _ => Ok(Value::Null),
    });
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let (shell, cx) =
        app.add_window_view(move |window, cx| Shell::new(binder, model, calls, window, cx));
    cx.simulate_resize(size(px(1200.), px(800.)));
    redraw(cx);
    let plugin_of = |tab: &Value| -> Value {
        file.shared["start"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|card| card["tabs"].as_array().into_iter().flatten())
            .find(|entry| &entry["tab"] == tab)
            .map(|entry| entry["plugin"].clone())
            .unwrap_or(Value::Null)
    };
    for (index, step) in case.fields["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if let Some(tab) = step.get("modified") {
            // The view of the tab reports its changes that are not saved, as the page of its plugin does.
            let call = json!({"surface": tab, "plugin": plugin_of(tab), "generation": 1, "id": 100 + index,
                "command": "tab.modified", "params": true});
            cx.update(|_, cx| shell.update(cx, |shell, cx| shell.view_call(&call, cx)));
            redraw(cx);
            continue;
        }
        let command = step["command"]
            .as_str()
            .ok_or_else(|| format!("{}: a step has no command", case.name))?;
        let params = &step["params"];
        let answered =
            cx.update(|_, cx| shell.update(cx, |shell, cx| shell.answer(command, params, cx)));
        redraw(cx);
        if let Some(error) = step.get("error").and_then(Value::as_str) {
            match answered {
                Err(refusal) if refusal == error => continue,
                Err(refusal) => {
                    return Err(format!(
                        "{command} {params} was refused with {refusal:?}, not {error:?}"
                    ));
                }
                Ok(answer) => {
                    return Err(format!(
                        "{command} {params} answered {answer}, not the refusal {error:?}"
                    ));
                }
            }
        }
        let mut answer =
            answered.map_err(|refusal| format!("{command} {params} was refused: {refusal}"))?;
        // The member tab of an answer names its tab by its letter, as the steps do.
        if let Some(tab) = answer.get("tab").cloned() {
            answer["tab"] = letter(file, &tab);
        }
        if let Some(expected) = step.get("answer")
            && !same(&answer, expected)
        {
            return Err(format!(
                "{command} {params} answered {answer}, not {expected}"
            ));
        }
    }
    let grid = status(&shell, cx, "core.grid")?;
    let mut cards = Map::new();
    for card in grid["cards"].as_array().into_iter().flatten() {
        let id = card["id"].as_str().unwrap_or_default();
        if SIDES.contains(&id) {
            continue;
        }
        let tabs: Vec<Value> = card["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|tab| {
                json!({"tab": letter(file, &tab["tab"]), "active": tab["active"], "layer": tab["layer"],
                    "visible": tab["visible"], "notice": tab_notice(&tab["notice"])})
            })
            .collect();
        cards.insert(id.into(), Value::Array(tabs));
    }
    let actual = Value::Object(cards);
    if actual != case.fields["grid"] {
        return Err(format!(
            "the tabs of core.grid are {actual}, not {}",
            case.fields["grid"]
        ));
    }
    // The member layers of core.grid lists the tabs of the layers without a home; a status without it stays null and fails here.
    let actual = match grid["layers"].as_array() {
        Some(tabs) => Value::Array(
            tabs.iter()
                .map(|tab| {
                    json!({"tab": letter(file, &tab["tab"]), "active": tab["active"], "layer": tab["layer"],
                        "visible": tab["visible"], "notice": tab_notice(&tab["notice"])})
                })
                .collect(),
        ),
        None => Value::Null,
    };
    let expected = case.fields.get("gridLayers").cloned().unwrap_or(json!([]));
    if actual != expected {
        return Err(format!(
            "the member layers of core.grid is {actual}, not {expected}"
        ));
    }
    let layers: Vec<Value> = status(&shell, cx, "core.layers")?
        .as_array()
        .into_iter()
        .flatten()
        .map(|layer| json!({"tab": letter(file, &layer["tab"]), "home": layer["home"]}))
        .collect();
    let actual = Value::Array(layers);
    if actual != case.fields["layers"] {
        return Err(format!(
            "the layers of core.layers are {actual}, not {}",
            case.fields["layers"]
        ));
    }
    if let Some(expected) = case.fields.get("memory") {
        let memory = status(&shell, cx, "core.tab.memory")?;
        let mut shown = Map::new();
        for tab in expected
            .as_object()
            .into_iter()
            .flatten()
            .map(|(tab, _)| tab)
        {
            let holds = memory["tabs"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|entry| entry["tab"] == json!(tab))
                .and_then(|entry| entry["reasons"].as_array())
                .is_some_and(|reasons| reasons.contains(&json!("shown")));
            shown.insert(tab.clone(), json!(holds));
        }
        let actual = Value::Object(shown);
        if &actual != expected {
            return Err(format!(
                "the reason shown of core.tab.memory is {actual}, not {expected}"
            ));
        }
    }
    let Some(expected) = case.fields.get("stored") else {
        return Ok(());
    };
    let layout = status(&shell, cx, "core.layout")?;
    let mut cards = Map::new();
    stored(&layout["state"]["root"], &mut cards);
    let actual = Value::Object(cards);
    if &actual != expected {
        return Err(format!(
            "the cards of the stored layout are {actual}, not {expected}"
        ));
    }
    // A stored layout without layers without a home does not store the member layers.
    let actual = Value::Array(
        layout["layers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(
                |tab| json!({"tab": letter(file, &tab["id"]), "layer": tab.get("layer").is_some()}),
            )
            .collect(),
    );
    let expected = case
        .fields
        .get("storedLayers")
        .cloned()
        .unwrap_or(json!([]));
    match actual == expected {
        true => Ok(()),
        false => Err(format!(
            "the member layers of the stored layout is {actual}, not {expected}"
        )),
    }
}

/// same tells whether two JSON values are the same value: a number is compared by the double that it denotes, so a frame of the
/// workbench, which holds doubles and writes 80 as 80.0, is the frame 80 of a case, as JSON and the page read both.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b)))
        }
        _ => a == b,
    }
}

/// tab_notice is the notice of a tab of core.grid as the cases compare it, {kind, title}, or null without one.
fn tab_notice(notice: &Value) -> Value {
    if notice.is_null() {
        return Value::Null;
    }
    json!({"kind": notice["kind"], "title": notice["title"]})
}
