//! The shared cases of the questions about modified surfaces before an operation that ends them
//! (`docs/spec/cases/modified-settle.json`, [tab reports](../../../docs/spec/plugins.md#tab-reports)) run against the questions of
//! the gpuikit workbench: each case is one named test that compares `modified_questions` for the spaces, the saves, the modified
//! surfaces and the kept surface of the case with what the case returns.

mod support;

use std::{collections::BTreeMap, sync::Arc};

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;
use soksak_workbench_gpuikit::modified_settle::{SettleSpace, modified_questions};
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "modified-settle.json";
    let lists = [List {
        name: "cases",
        fields: &["spaces", "saves", "modified", "kept", "returns"],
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
                        questions_of_the_case(&file.cases[index]).map_err(Failed::from)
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

/// questions_of_the_case compares the questions about the modified surfaces of case with the questions that the case returns.
fn questions_of_the_case(case: &Case) -> Result<(), String> {
    let spaces: Vec<SettleSpace> = serde_json::from_value(case.fields["spaces"].clone())
        .map_err(|error| format!("the spaces of the case do not read: {error}"))?;
    let saves: BTreeMap<String, String> = serde_json::from_value(case.fields["saves"].clone())
        .map_err(|error| format!("the saves of the case do not read: {error}"))?;
    let modified: Vec<String> = serde_json::from_value(case.fields["modified"].clone())
        .map_err(|error| format!("the modified surfaces of the case do not read: {error}"))?;
    let kept = match &case.fields["kept"] {
        Value::Null => None,
        Value::String(surface) => Some(surface.as_str()),
        other => {
            return Err(format!(
                "the kept surface of the case is {other}, not a text or null"
            ));
        }
    };
    let actual = serde_json::to_value(modified_questions(&spaces, &saves, &modified, kept))
        .map_err(|error| error.to_string())?;
    let expected: &Value = &case.fields["returns"];
    match &actual == expected {
        true => Ok(()),
        false => Err(format!("the questions are {actual}, not {expected}")),
    }
}
