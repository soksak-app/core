//! The shared cases of the effective look (`docs/spec/cases/look-settings.json`, [values](../../../docs/spec/settings.md#values)) run
//! against the model of the gpuikit workbench: each case is one named test that stores the common settings of the case through
//! `core.settings.change` in the common scope, and compares the look that the model applies, the radius of a card, the half gap, the
//! font of the window and the base text size, with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::shell::Model;
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "look-settings.json";
    let lists = [List {
        name: "cases",
        fields: &["settings", "look"],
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
                        look_of_the_settings(&file.cases[index]).map_err(Failed::from)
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

/// look_of_the_settings stores the settings of case in the common scope of a window and compares the look that its model applies
/// with the look of the case.
// contract: settings.look.sets-the-measures
fn look_of_the_settings(case: &Case) -> Result<(), String> {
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
    let expected: &Value = &case.fields["look"];
    let number = |key: &str| {
        expected[key]
            .as_f64()
            .ok_or_else(|| format!("the {key} of the look of the case is no number"))
    };
    let look = (
        f64::from(applied.radius),
        f64::from(applied.half_gap()?),
        applied.font.as_str(),
        f64::from(applied.size),
    );
    let wanted = (
        number("radius")?,
        number("halfGap")?,
        expected["font"]
            .as_str()
            .ok_or("the font of the look of the case is no text")?,
        number("size")?,
    );
    match look == wanted {
        true => Ok(()),
        false => Err(format!(
            "the look (radius, half gap, font, size) is {look:?}, not {wanted:?}"
        )),
    }
}
