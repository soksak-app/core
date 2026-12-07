//! The shared cases of the inset of the stage (`docs/spec/cases/stage-inset.json`, [values](../../../docs/spec/settings.md#values))
//! run against the model of the gpuikit workbench: each case is one named test that stores the common settings of the case through
//! `core.settings.change` in the common scope, and compares the inset that the look of the model gives the stage, which the plane of
//! the window is drawn at, with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::json;
use soksak_workbench_gpuikit::shell::Model;
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "stage-inset.json";
    let lists = [List {
        name: "cases",
        fields: &["settings", "inset"],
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
                        inset_of_the_settings(&file.cases[index]).map_err(Failed::from)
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

/// inset_of_the_settings stores the settings of case in the common scope of a window and compares the inset of the stage that the
/// look of its model gives with the inset of the case.
// contract: settings.look.stage-inset
fn inset_of_the_settings(case: &Case) -> Result<(), String> {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[])?;
    let settings = case.fields["settings"]
        .as_object()
        .ok_or("the settings of the case are no object")?;
    for (key, value) in settings {
        let change =
            model.setting_change(&json!({"key": key, "value": value, "scope": "common"}))?;
        model.apply_setting(change)?;
    }
    let applied = model
        .look()?
        .ok_or("the window has no look before the appearance of the system")?;
    let inset = f64::from(applied.stage_inset(&applied.palette()?));
    let wanted = case.fields["inset"]
        .as_f64()
        .ok_or("the inset of the case is no number")?;
    match inset == wanted {
        true => Ok(()),
        false => Err(format!("the inset of the stage is {inset}, not {wanted}")),
    }
}
