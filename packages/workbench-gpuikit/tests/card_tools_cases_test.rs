//! The shared cases of the tool row of a card head and the close button of its tabs (`docs/spec/cases/card-tools.json`,
//! [card tools](../../../docs/spec/example-model.md#card-tools)) run against the row of the gpuikit workbench: each case is one named
//! test that compares `card_tool_row` or `tab_close_shown` for the holds of the case with what the case returns.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::cards::{CardToolCan, CardToolState, card_tool_row, tab_close_shown};
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "card-tools.json";
    let lists = [
        List {
            name: "rows",
            fields: &["fullscreen", "owned", "can", "leads", "leader", "returns"],
        },
        List {
            name: "tabCloses",
            fields: &["owned", "closable", "returns"],
        },
    ];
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
                        run_case(&file.cases[index]).map_err(Failed::from)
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

/// flag reads the boolean member key of fields.
fn flag(fields: &Value, key: &str) -> Result<bool, String> {
    fields[key]
        .as_bool()
        .ok_or_else(|| format!("{key} of the case is {}, not a boolean", fields[key]))
}

/// run_case compares the row or the close button of the holds of case with what the case returns.
// contract: card.tools.cases-give-the-tools-and-the-tab-closes
fn run_case(case: &Case) -> Result<(), String> {
    let fields = Value::Object(case.fields.clone());
    let actual = match case.list.as_str() {
        "rows" => {
            // owned is null for a card of the person, else the members of the nearest owned group, whose tools may be absent.
            let owned = match &fields["owned"] {
                Value::Null => None,
                Value::Object(members) => Some(match members.get("tools") {
                    None => None,
                    Some(tools) => Some(
                        tools
                            .as_array()
                            .ok_or("the tools of the case are no list")?
                            .iter()
                            .map(|tool| tool.as_str().map(str::to_string))
                            .collect::<Option<Vec<_>>>()
                            .ok_or("a tool of the case is no text")?,
                    ),
                }),
                other => return Err(format!("the owned of the case is {other}")),
            };
            let can = &fields["can"];
            let state = CardToolState {
                fullscreen: flag(&fields, "fullscreen")?,
                owned,
                can: CardToolCan {
                    close: flag(can, "close")?,
                    x: flag(can, "x")?,
                    y: flag(can, "y")?,
                    gx: flag(can, "gx")?,
                    gy: flag(can, "gy")?,
                },
                leads: flag(&fields, "leads")?,
                leader: flag(&fields, "leader")?,
            };
            Value::from(
                card_tool_row(&state)
                    .iter()
                    .map(|tool| json!({"key": tool.key, "enabled": tool.enabled, "title": tool.title}))
                    .collect::<Vec<_>>(),
            )
        }
        _ => json!(tab_close_shown(
            flag(&fields, "owned")?,
            flag(&fields, "closable")?
        )),
    };
    let expected = &fields["returns"];
    match &actual == expected {
        true => Ok(()),
        false => Err(format!("the case answers {actual}, not {expected}")),
    }
}
