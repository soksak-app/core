//! The shared cases of the body of an empty card (`docs/spec/cases/empty-card.json`,
//! [empty card](../../../docs/spec/example-model.md#empty-card)) run against the body that the gpuikit workbench draws: each case is
//! one named test that compares `empty_card_body` for the number of tabs and the fullscreen state of the case with the body of the
//! case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::cards::empty_card_body;
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "empty-card.json";
    let lists = [List {
        name: "cases",
        fields: &["card", "returns"],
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
                        body_of_the_case(&file.cases[index]).map_err(Failed::from)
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

/// body_of_the_case compares the body of a card with the number of tabs and the fullscreen state of the card of case with the body
/// that the case returns.
// contract: card.empty.cases-give-the-body
fn body_of_the_case(case: &Case) -> Result<(), String> {
    let card = &case.fields["card"];
    let tabs = card["tabs"]
        .as_u64()
        .and_then(|tabs| usize::try_from(tabs).ok())
        .ok_or("the tabs of the case are no count")?;
    let fullscreen = card["fullscreen"]
        .as_bool()
        .ok_or("the fullscreen of the case is no boolean")?;
    let actual = match empty_card_body(tabs, fullscreen) {
        None => Value::Null,
        Some(state) => json!({
            "line": state.line, "action": state.action, "enabled": state.enabled, "title": state.title,
        }),
    };
    let expected: &Value = &case.fields["returns"];
    match &actual == expected {
        true => Ok(()),
        false => Err(format!("the body is {actual}, not {expected}")),
    }
}
