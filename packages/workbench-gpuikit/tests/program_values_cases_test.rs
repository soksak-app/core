//! The shared cases of the program state values (`docs/spec/cases/program-values.json`,
//! [value](../../../docs/spec/program-state.md#value)) run against the check of the gpuikit workbench: each case is one named test
//! that checks its value and compares the program state that the check gives, or the text of its refusal, with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::program_state::program_value;
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "program-values.json";
    let lists = [List {
        name: "cases",
        fields: &["value", "program", "problem"],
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

/// checked checks the value of case and compares the program state that the check gives, as `core.grid` reports it, and the text of
/// its refusal with the program and the problem of the case.
// contract: program-state.value-check
fn checked(case: &Case) -> Result<(), String> {
    let (program, problem) = match program_value(&case.fields["value"]) {
        Ok(program) => (
            program.map_or(Value::Null, |program| program.value()),
            Value::Null,
        ),
        Err(problem) => (Value::Null, json!(problem)),
    };
    if program != case.fields["program"] || problem != case.fields["problem"] {
        return Err(format!(
            "{}: the check gives the program {program} and the problem {problem}, not {} and {}",
            case.name, case.fields["program"], case.fields["problem"]
        ));
    }
    Ok(())
}
