//! The shared cases of the theme swatches (`docs/spec/cases/settings-theme-swatches.json`, [theme](../../../docs/spec/settings.md#theme))
//! run against the settings tab of the gpuikit shell: the window starts with the default settings and shows the look page in the common
//! scope, and the cases run in order on it, so each case is one named test that presses the swatch of each case before it and of its own
//! case through the binder. The swatches are the elements `core.settings-tab.theme`, each named by the radio of the accessibility tree
//! at its bounds; each
//! press makes the one host write of `core.settings.theme` with the parameters of its case, and then the swatch of the case is the one
//! selected swatch.

mod support;

#[path = "support/plugin_state.rs"]
mod plugin_state;
#[path = "support/roles.rs"]
mod roles;

use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

use gpui_kit::{Role, TestAppContext, VisualTestContext, base::test_support, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_host::{arguments::decode, workspace};
use soksak_workbench_gpuikit::{
    binder::Binder,
    host_calls::Calls,
    registry::answer,
    shell::{Model, Shell},
};
use support::cases::{CaseFile, List, load};

/// The element name of a swatch.
const SWATCH: &str = "core.settings-tab.theme";

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-theme-swatches.json";
    let lists = [List {
        name: "cases",
        fields: &["press", "params", "selected"],
    }];
    let trials = match load(path, &lists, &["themes", "selected"]) {
        Ok(file) => {
            let file = Arc::new(file);
            (0..file.cases.len())
                .map(|index| {
                    let file = file.clone();
                    let name = format!(
                        "{path}: {}: {}",
                        file.cases[index].list, file.cases[index].name
                    );
                    Trial::test(name, move || presses(&file, index).map_err(Failed::from))
                })
                .collect()
        }
        Err(error) => vec![Trial::test(path.to_string(), move || {
            Err(Failed::from(error))
        })],
    };
    libtest_mimic::run(&arguments, trials).exit();
}

/// host returns the calls of a host that answers the appearance of the system dark and stores each `workspace settings`, which it
/// records in writes; the settings tab and the swatches call no other host call.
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
            // The tab state store that the window reads when it opens is empty.
            ("workspace", Some("tabState")) => Ok(Value::Null),
            ("workspace", Some("settings")) => {
                decode::<workspace::Request>("request", &argument)?;
                writes.lock().expect("the writes").push(argument);
                Ok(Value::Null)
            }
            // The event writer of the workbench delivers its batches through log, which the host answers with null.
            // The host holds the theme that the workbench sends before a placement and answers null.
            ("setTheme", _) => Ok(Value::Null),
            ("log", _) => Ok(Value::Null),
            _ => Err(format!("the swatches call no host call {name} {argument}")),
        },
    )
}

/// swatches returns the swatches of the last frame in the order of the elements `core.settings-tab.theme`, each the name of the radio
/// of the accessibility tree at the bounds of its element and whether that radio is checked.
fn swatches(binder: &Binder, cx: &mut VisualTestContext) -> Result<Vec<(String, bool)>, String> {
    let radios: Vec<_> = cx.update(|window, _| {
        test_support::snapshots(window)
            .into_iter()
            .filter(|snapshot| snapshot.role() == Some(Role::RadioButton))
            .map(|snapshot| {
                (
                    snapshot.bounds(),
                    snapshot.label().map(str::to_string),
                    snapshot.checked() == Some(true),
                )
            })
            .collect()
    });
    binder
        .tree()
        .iter()
        .filter(|element| element.name == SWATCH)
        .map(|element| {
            let bounds = element
                .bounds
                .ok_or_else(|| format!("the swatch {} is out of the layout", element.index))?;
            match radios.iter().find(|(at, _, _)| *at == bounds) {
                Some((_, Some(label), on)) => Ok((label.clone(), *on)),
                _ => Err(format!(
                    "no named radio stands at the swatch {} {bounds:?}",
                    element.index
                )),
            }
        })
        .collect()
}

/// selected returns the themes of the selected swatches.
fn selected(swatches: &[(String, bool)]) -> Vec<String> {
    swatches
        .iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| name.clone())
        .collect()
}

/// presses opens the look page of the settings tab of a window with the default settings, checks the swatches before the first
/// press, presses the swatch of each case up to the case at last through the binder and compares the host write of each press and
/// the selected swatch after it with its case.
// contract: settings.theme.swatches-choose-the-theme
fn presses(file: &CaseFile, last: usize) -> Result<(), String> {
    let themes: Vec<String> = serde_json::from_value(file.shared["themes"].clone())
        .map_err(|error| format!("the themes of the file: {error}"))?;
    let model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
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
    press(&binder, cx, "core.chrome.settings", 0)?;
    let page = cx.update(|_, cx| shell.read(cx).model().settings.page.clone());
    if page != "look" {
        return Err(format!("the settings tab opens the page {page}, not look"));
    }
    let shown = swatches(&binder, cx)?;
    let names: Vec<String> = shown.iter().map(|(name, _)| name.clone()).collect();
    if names != themes {
        return Err(format!("the swatches are {names:?}, not {themes:?}"));
    }
    let count = binder
        .tree()
        .iter()
        .filter(|element| {
            element.name == SWATCH && element.command.as_deref() == Some("core.settings.theme")
        })
        .count();
    if count != themes.len() {
        return Err(format!(
            "{count} elements {SWATCH} run core.settings.theme, not {}",
            themes.len()
        ));
    }
    if json!(selected(&shown)) != json!([file.shared["selected"]]) {
        return Err(format!(
            "the selected swatches are {:?}, not {}",
            selected(&shown),
            file.shared["selected"]
        ));
    }
    for case in &file.cases[..=last] {
        let name = &case.name;
        let theme = case.fields["press"]
            .as_str()
            .ok_or_else(|| format!("{name}: the press is no text"))?;
        let index = themes
            .iter()
            .position(|each| each == theme)
            .ok_or_else(|| format!("{name}: no swatch of {theme}"))?;
        // The swatch runs the command with the parameters of the case when the host write is the one that they ask for.
        let want = cx
            .update(|_, cx| shell.read(cx).model().theme_change(&case.fields["params"]))
            .map_err(|error| format!("{name}: the parameters of the case fail: {error}"))?
            .request();
        let before = writes.lock().expect("the writes").len();
        press(&binder, cx, SWATCH, index)?;
        let written = writes.lock().expect("the writes")[before..].to_vec();
        if written != [want.clone()] {
            return Err(format!("{name}: the press wrote {written:?}, not {want}"));
        }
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
            return Err(format!("{name}: the window showed {failures:?}"));
        }
        let now = selected(&swatches(&binder, cx)?);
        if json!(now) != json!([case.fields["selected"]]) {
            return Err(format!(
                "{name}: the selected swatches are {now:?}, not {}",
                case.fields["selected"]
            ));
        }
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
