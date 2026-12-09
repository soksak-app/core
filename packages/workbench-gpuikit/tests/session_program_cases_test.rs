//! The shared cases of the program state reports of owned sessions (`docs/spec/cases/session-program.json`,
//! [owned sessions](../../../docs/spec/plugins.md#owned-sessions)) run against the model of the gpuikit workbench: each case is one
//! named test that applies the reports of the file in order up to its own, and compares the program of the session ses-keep, the error
//! that its report showed and the event `workbench.session.program` that it published with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    owned_sessions::{OwnedSession, SessionInput},
    shell::Model,
};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "session-program.json";
    let lists = [List {
        name: "cases",
        fields: &["surface", "body", "program", "failure", "published"],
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
                    Trial::test(name, move || checked(&file, index).map_err(Failed::from))
                })
                .collect()
        }
        Err(error) => vec![Trial::test(path.to_string(), move || {
            Err(Failed::from(error))
        })],
    };
    libtest_mimic::run(&arguments, trials).exit();
}

/// opened returns the owned session session of the plugin fixture-session owned by owner, open with the program null.
fn opened(session: &str, owner: &str) -> OwnedSession {
    OwnedSession {
        session: session.to_string(),
        plugin: "fixture-session".to_string(),
        sidecar: "@scope/fixture-sidecar".to_string(),
        owner: owner.to_string(),
        program: None,
        params: Value::Null,
        input: SessionInput::default(),
        deferred: false,
        started: true,
    }
}

/// checked applies the reports of file up to the case at index to a window whose session ses-keep is owned by tab-aaaaa1 and whose
/// session ses-other is owned by tab-bbbbb1, and compares what the report of the case did with the case.
// contract: session.program.cases-apply-the-reports
fn checked(file: &CaseFile, index: usize) -> Result<(), String> {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[])?;
    model.sessions.open = vec![
        opened("ses-keep", "tab-aaaaa1"),
        opened("ses-other", "tab-bbbbb1"),
    ];
    let mut shown = (Value::Null, Value::Null);
    for case in &file.cases[..=index] {
        let (failures, events) = (model.failures.len(), model.events.len());
        model.session_message(
            case.fields["surface"].as_str().unwrap_or_default(),
            &case.fields["body"],
        );
        let failure = model.failures[failures..]
            .iter()
            .map(|failure| json!({"where": failure.place, "text": failure.text}))
            .next_back()
            .unwrap_or(Value::Null);
        let published = model.events[events..]
            .iter()
            .filter(|event| event.event == "workbench.session.program")
            .map(|event| event.fields.clone())
            .next_back()
            .unwrap_or(Value::Null);
        shown = (failure, published);
    }
    let case: &Case = &file.cases[index];
    let program = model.sessions_status()[0]["program"].clone();
    if program != case.fields["program"]
        || shown.0 != case.fields["failure"]
        || shown.1 != case.fields["published"]
    {
        return Err(format!(
            "{}: the report gives the program {program}, the failure {} and the event {}, not {}, {} and {}",
            case.name,
            shown.0,
            shown.1,
            case.fields["program"],
            case.fields["failure"],
            case.fields["published"]
        ));
    }
    Ok(())
}
