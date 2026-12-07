//! The shared cases of the check of the settings sets and links (`docs/spec/cases/settings-sidebars.json`,
//! [stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)) run against the model of the gpuikit workbench: each
//! case is one named test that runs `core.settings.change {key, value}` in the common scope of a window that loaded the plugins of the
//! file and declares its sidebars, and compares the refusal, or the stored value, with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::shell::Model;
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-sidebars.json";
    let lists = [List {
        name: "cases",
        fields: &["key", "value", "error"],
    }];
    let trials = match load(path, &lists, &["plugins", "sidebars"]) {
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
                        refused_or_stored(&file, &file.cases[index]).map_err(Failed::from)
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

/// refused_or_stored runs the change of case in the common scope of a window that loaded the plugins of file and declares its
/// sidebars, and compares its refusal with the error of the case, or the applied value after the stored change with its value.
// contract: settings.sidebars.checked-against-the-loaded-plugins
fn refused_or_stored(file: &CaseFile, case: &Case) -> Result<(), String> {
    let plugins = file.shared["plugins"]
        .as_array()
        .ok_or("settings-sidebars.json: plugins is not a list")?;
    let environment = json!({
        "workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}},
        "sidebars": file.shared["sidebars"],
    });
    let mut model = Model::declared("main", &environment, plugins)?;
    let key = case.fields["key"]
        .as_str()
        .ok_or("the key of the case is no text")?;
    let value = &case.fields["value"];
    let changed = model.setting_change(&json!({"key": key, "value": value, "scope": "common"}));
    match (&case.fields["error"], changed) {
        (Value::String(error), Err(refusal)) if *error == refusal => {
            if model.applied(key).0 != file.shared["sidebars"][key] {
                return Err(format!("the refused change changed {key}"));
            }
            Ok(())
        }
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
