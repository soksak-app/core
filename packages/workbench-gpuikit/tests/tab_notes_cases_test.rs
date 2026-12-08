//! The shared cases of the note of a tab (`docs/spec/cases/tab-notes.json`, [note](../../../docs/spec/activity.md#note)) run
//! against the note of the gpuikit workbench: each case is one named test that compares what [`tab_note`] gives with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::activity::tab_note;
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "tab-notes.json";
    let lists = [List {
        name: "cases",
        fields: &["plugin", "tab", "statuses", "returns"],
    }];
    let trials = match load(path, &lists, &[]) {
        Ok(file) => {
            let file = Arc::new(file);
            (0..file.cases.len())
                .map(|index| {
                    let file = file.clone();
                    let name = format!("{path}: {}", file.cases[index].name);
                    Trial::test(name, move || {
                        checked(&file.cases[index]).map_err(Failed::from)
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

/// checked runs case through the note of a tab and compares what it gives with the returns of the case.
fn checked(case: &Case) -> Result<(), String> {
    let fields = &case.fields;
    let text = |name: &str| {
        fields[name]
            .as_str()
            .ok_or_else(|| format!("{}: {name} is not a text", case.name))
    };
    let statuses = fields["statuses"]
        .as_array()
        .ok_or_else(|| format!("{}: statuses is not a list", case.name))?;
    let statuses: Vec<(&str, Option<&Value>)> = statuses
        .iter()
        .map(|status| {
            (
                status["name"].as_str().unwrap_or_default(),
                status.get("value"),
            )
        })
        .collect();
    let (note, error) = tab_note(text("plugin")?, text("tab")?, &statuses);
    let given = json!({"note": note, "error": error});
    if given != fields["returns"] {
        return Err(format!(
            "{}: the note gives {given}, not {}",
            case.name, fields["returns"]
        ));
    }
    Ok(())
}
