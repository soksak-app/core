//! The shared cases of the settings that plugins declare (`docs/spec/cases/settings-plugin-values.json`,
//! [settings declarations](../../../docs/spec/plugins.md#settings-declarations)) run against the model of the gpuikit workbench: each
//! case is one named test in a window that loaded the plugins of the file with the settings of its environment declaration; a case of
//! loads compares the refusal of a window that loads the plugins with the settings of the case, a case of missing compares the
//! missing keys, the applied value and the shown errors of a window that loads them with the settings of the case, a case of defaults
//! compares the
//! applied value of its key, and a case of cases runs `core.settings.change {key, value}` in the common scope and compares the
//! refusal, or the stored value, with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::shell::Model;
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-plugin-values.json";
    let lists = [
        List {
            name: "loads",
            fields: &["environment", "error"],
        },
        List {
            name: "missing",
            fields: &["environment", "key", "error"],
        },
        List {
            name: "defaults",
            fields: &["key", "value"],
        },
        List {
            name: "cases",
            fields: &["key", "value", "error"],
        },
    ];
    let trials = match load(path, &lists, &["plugins", "environment"]) {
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
                            "loads" => refused_at_load(&file, case),
                            "missing" => marked_missing_at_load(&file, case),
                            "defaults" => applies_its_default(&file, case),
                            _ => refused_or_stored(&file, case),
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

/// window returns the model of a window that loaded the plugins of file, whose environment declaration gives the settings of file.
fn window(file: &CaseFile) -> Result<Model, String> {
    window_with(file, &file.shared["environment"])
}

/// window_with returns the model of a window that loaded the plugins of file, whose environment declaration gives settings.
fn window_with(file: &CaseFile, settings: &Value) -> Result<Model, String> {
    let plugins = file.shared["plugins"]
        .as_array()
        .ok_or("settings-plugin-values.json: plugins is not a list")?;
    let environment = json!({
        "workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}},
        "settings": settings,
    });
    Model::declared("main", &environment, plugins)
}

/// refused_at_load compares the refusal of a window that loads the plugins of file with the settings of the environment of case with
/// its error.
// contract: settings.plugin-values.declared-by-the-loaded-plugins
fn refused_at_load(file: &CaseFile, case: &Case) -> Result<(), String> {
    match (
        &case.fields["error"],
        window_with(file, &case.fields["environment"]),
    ) {
        (Value::String(error), Err(refusal)) if *error == refusal => Ok(()),
        (expected, Ok(_)) => Err(format!("the window loaded, not refused with {expected}")),
        (expected, Err(refusal)) => Err(format!(
            "the window was refused with {refusal}, not {expected}"
        )),
    }
}

/// marked_missing_at_load compares the missing keys of a window that loads the plugins of file with the settings of the environment of
/// case with its key, and checks that the key has no applied value and that the window shows the error of case once.
// contract: settings.plugin-values.declared-by-the-loaded-plugins
fn marked_missing_at_load(file: &CaseFile, case: &Case) -> Result<(), String> {
    let model = window_with(file, &case.fields["environment"])?;
    let key = case.fields["key"]
        .as_str()
        .ok_or("the key of the case is no text")?;
    let missing: Vec<&str> = model.missing().map(|(key, _)| key).collect();
    if missing != [key] {
        return Err(format!("the missing settings are {missing:?}, not [{key}]"));
    }
    if !model.applied(key).0.is_null() {
        return Err(format!(
            "the missing setting {key} has the value {}",
            model.applied(key).0
        ));
    }
    let shown = model
        .failures
        .iter()
        .filter(|failure| case.fields["error"] == failure.text.as_str())
        .count();
    match shown {
        1 => Ok(()),
        _ => Err(format!(
            "the load error {} shows {shown} times, not once",
            case.fields["error"]
        )),
    }
}

/// applies_its_default compares the applied value of the key of case, before any change, with its value.
// contract: settings.plugin-values.declared-by-the-loaded-plugins
fn applies_its_default(file: &CaseFile, case: &Case) -> Result<(), String> {
    let model = window(file)?;
    let key = case.fields["key"]
        .as_str()
        .ok_or("the key of the case is no text")?;
    match model.applied(key).0 == case.fields["value"] {
        true => Ok(()),
        false => Err(format!(
            "the applied {key} is {}, not {}",
            model.applied(key).0,
            case.fields["value"]
        )),
    }
}

/// refused_or_stored runs the change of case in the common scope, and compares its refusal with the error of the case, or the applied
/// value after the stored change with its value.
// contract: settings.plugin-values.declared-by-the-loaded-plugins
fn refused_or_stored(file: &CaseFile, case: &Case) -> Result<(), String> {
    let mut model = window(file)?;
    let key = case.fields["key"]
        .as_str()
        .ok_or("the key of the case is no text")?;
    let value = &case.fields["value"];
    let changed = model.setting_change(&json!({"key": key, "value": value, "scope": "common"}));
    match (&case.fields["error"], changed) {
        (Value::String(error), Err(refusal)) if *error == refusal => match model.common.get(key) {
            None => Ok(()),
            Some(stored) => Err(format!("the refused change stored {key} {stored}")),
        },
        (Value::Null, Ok(change)) => {
            model.apply_setting(change)?;
            match model.applied(key).0 == *value {
                true => Ok(()),
                false => Err(format!(
                    "the applied {key} is {}, not the stored {value}",
                    model.applied(key).0
                )),
            }
        }
        (expected, answer) => Err(format!(
            "the change answered {answer:?}, not the error {expected}"
        )),
    }
}
