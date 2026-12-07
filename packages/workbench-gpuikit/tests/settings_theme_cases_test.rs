//! The shared cases of `core.settings.theme` (`docs/spec/cases/settings-theme.json`, [values](../../../docs/spec/settings.md#values))
//! run against the model of the gpuikit workbench: each case is one named test whose window holds the stored common settings of the
//! case and shows no project, takes the change that `core.settings.theme` with the parameters of the case asks for, and compares the
//! refusal, the one host write of the change and the common settings that the window then holds with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::shell::Model;
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-theme.json";
    let lists = [List {
        name: "cases",
        fields: &["settings", "params", "error", "stored"],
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
                        theme_of_the_case(&file.cases[index]).map_err(Failed::from)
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

/// theme_of_the_case runs `core.settings.theme` with the parameters of case on a window whose common settings are the settings of
/// case, and compares the refusal, or the host write and the common settings after it, with case.
// contract: settings.theme.writes-the-shape
fn theme_of_the_case(case: &Case) -> Result<(), String> {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[])?;
    model.common = case.fields["settings"]
        .as_object()
        .ok_or("the settings of the case are no object")?
        .clone();
    let stored = &case.fields["stored"];
    match (
        model.theme_change(&case.fields["params"]),
        &case.fields["error"],
    ) {
        (Err(error), Value::String(expected)) if &error == expected => {}
        (Err(error), expected) => {
            return Err(format!(
                "core.settings.theme failed with {error}, not {expected}"
            ));
        }
        (Ok(change), Value::Null) => {
            // The host stores the patch of the one write into the common settings, and the window takes the same change.
            let request = change.request();
            let mut written = model.common.clone();
            match (
                &request["kind"],
                request.get("id"),
                request["patch"].as_object(),
            ) {
                (kind, None, Some(patch)) if kind == "settings" => {
                    written.extend(patch.clone());
                }
                _ => {
                    return Err(format!(
                        "the write {request} is no write of the common settings"
                    ));
                }
            }
            if &Value::Object(written) != stored {
                return Err(format!(
                    "the write {request} stores other settings than {stored}"
                ));
            }
            model.apply_setting(change)?;
        }
        (Ok(change), expected) => {
            return Err(format!(
                "core.settings.theme asked for {}, not the error {expected}",
                change.request()
            ));
        }
    }
    match &Value::Object(model.common.clone()) == stored {
        true => Ok(()),
        false => Err(format!(
            "the common settings are {:?}, not {stored}",
            model.common
        )),
    }
}
