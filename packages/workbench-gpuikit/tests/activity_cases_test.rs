//! The shared cases of the activities of a window (`docs/spec/cases/activity.json`, [activity](../../../docs/spec/activity.md)) run
//! against the derivation of the gpuikit workbench: each case of `tabs`, `backgrounds` and `windows` is one named test that compares
//! what the derivation gives with the case. The cases of `records` state the record of the host, which `packages/host/rust` runs.

mod support;

use std::{collections::BTreeMap, sync::Arc};

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::activity::{
    ACTIVITIES, background_activity, tab_activity, window_activity,
};
use support::cases::{Case, List, load};

// contract: activity.every-case
fn main() {
    let arguments = Arguments::from_args();
    let path = "activity.json";
    let lists = [
        List {
            name: "tabs",
            fields: &["plugin", "tab", "statuses", "returns"],
        },
        List {
            name: "backgrounds",
            fields: &["sidecar", "tab", "value", "returns"],
        },
        List {
            name: "windows",
            fields: &["projects", "tabs", "returns"],
        },
        List {
            name: "records",
            fields: &["steps"],
        },
    ];
    let trials = match load(path, &lists, &[]) {
        Ok(file) => {
            let file = Arc::new(file);
            (0..file.cases.len())
                .filter(|index| file.cases[*index].list != "records")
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

/// checked runs case through the derivation of its list and compares what the derivation gives with the returns of the case.
fn checked(case: &Case) -> Result<(), String> {
    let fields = &case.fields;
    let text = |name: &str| {
        fields[name]
            .as_str()
            .ok_or_else(|| format!("{}: {name} is not a text", case.name))
    };
    let given = match case.list.as_str() {
        "tabs" => {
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
            let (activity, error) = tab_activity(text("plugin")?, text("tab")?, &statuses);
            json!({"activity": activity, "error": error})
        }
        "backgrounds" => {
            let (activity, error) =
                background_activity(text("sidecar")?, text("tab")?, &fields["value"]);
            json!({"activity": activity, "error": error})
        }
        _ => {
            let projects = fields["projects"]
                .as_array()
                .ok_or_else(|| format!("{}: projects is not a list", case.name))?;
            let projects: Vec<(&str, &[Value])> = projects
                .iter()
                .map(|project| {
                    (
                        project["id"].as_str().unwrap_or_default(),
                        project["spaces"].as_array().map_or(&[][..], Vec::as_slice),
                    )
                })
                .collect();
            let mut tabs = BTreeMap::new();
            for (tab, value) in fields["tabs"]
                .as_object()
                .ok_or_else(|| format!("{}: tabs is not an object", case.name))?
            {
                let activity = ACTIVITIES
                    .into_iter()
                    .find(|known| value.as_str() == Some(*known))
                    .ok_or_else(|| format!("{}: tab {tab} has no activity: {value}", case.name))?;
                tabs.insert(tab.clone(), activity);
            }
            let derived = window_activity(&projects, &tabs)?;
            json!({"spaces": derived.spaces, "tabs": derived.tabs})
        }
    };
    if given != fields["returns"] {
        return Err(format!(
            "{}: the derivation gives {given}, not {}",
            case.name, fields["returns"]
        ));
    }
    Ok(())
}
