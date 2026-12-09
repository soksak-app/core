//! The shared cases of the close menu of a group card (`docs/spec/cases/group-close-menu.json`,
//! [headers](../../../docs/spec/groups.md#headers)) run against the menu of the gpuikit workbench: each case is one named test that
//! compares `group_close_menu` for the group and the fullscreen card of the case with what the case returns.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::card_commands::group_close_menu;
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "group-close-menu.json";
    let lists = [List {
        name: "cases",
        fields: &["group", "fullscreen", "owner", "returns"],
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
                        menu_of_the_case(&file.cases[index]).map_err(Failed::from)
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

/// menu_of_the_case compares the close menu of the group of case while the card fullscreen of case is fullscreen with the menu that
/// the case returns.
// contract: group.close-menu.cases-give-the-menu
fn menu_of_the_case(case: &Case) -> Result<(), String> {
    let group = case.fields["group"]
        .as_str()
        .ok_or("the group of the case is no text")?;
    let fullscreen = match &case.fields["fullscreen"] {
        Value::Null => None,
        Value::String(card) => Some(card.as_str()),
        other => {
            return Err(format!(
                "the fullscreen of the case is {other}, not a text or null"
            ));
        }
    };
    // default: a case without owner is a group of the person (docs/spec/groups.md#owned-groups).
    let owner = match case.fields.get("owner") {
        None | Some(Value::Null) => None,
        Some(Value::String(tab)) => Some(tab.as_str()),
        Some(other) => {
            return Err(format!(
                "the owner of the case is {other}, not a text or null"
            ));
        }
    };
    let actual = match group_close_menu(group, fullscreen, owner) {
        Ok(items) => json!({"items": items
            .iter()
            .map(|item| json!({"key": item.key, "name": item.name, "icon": item.icon}))
            .collect::<Vec<_>>()}),
        Err(refused) => json!({ "refused": refused }),
    };
    let expected: &Value = &case.fields["returns"];
    match &actual == expected {
        true => Ok(()),
        false => Err(format!("the menu is {actual}, not {expected}")),
    }
}
