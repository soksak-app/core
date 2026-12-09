//! The shared cases of 찾아보기 and of the page before installation (`docs/spec/cases/settings-plugin-preview.json`,
//! [browse](../../../docs/spec/settings.md#browse), [plugin page](../../../docs/spec/settings.md#plugin-page)) run against the model of
//! the gpuikit workbench: a window that loads no plugin reads the plugin state of the file, and each case of rows compares the row of
//! 찾아보기 at its position, and each case of pages the page that `core.settings-tab.plugin` opens, with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{commands::ModelCommand, plugin_state::StateRead, shell::Model};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-plugin-preview.json";
    let lists = [
        List {
            name: "rows",
            fields: &[
                "plugin", "position", "title", "badges", "about", "meta", "action",
            ],
        },
        List {
            name: "pages",
            fields: &[
                "plugin", "title", "badges", "meta", "install", "info", "needs", "note",
            ],
        },
    ];
    let trials = match load(path, &lists, &["state"]) {
        Ok(file) => {
            let file = Arc::new(file);
            (0..file.cases.len())
                .map(|index| {
                    let file = file.clone();
                    let name = format!("{path}: {}", file.cases[index].name);
                    Trial::test(name, move || {
                        shows_the_case(&file, &file.cases[index]).map_err(Failed::from)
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

/// pairs returns the pairs [text, text] of value.
fn pairs(value: &[(String, String)]) -> Value {
    Value::Array(value.iter().map(|(a, b)| json!([a, b])).collect())
}

/// shows_the_case compares the row of 찾아보기 or the page before installation of the plugin of case, in a window that read the plugin
/// state of file, with the case.
// contract: settings.plugins.page-before-installation
fn shows_the_case(file: &CaseFile, case: &Case) -> Result<(), String> {
    let environment =
        json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}});
    let mut model = Model::declared("main", &environment, &[])?;
    model.plugin_state = Some(StateRead::read(&file.shared["state"], &json!([])));
    let plugin = case.fields["plugin"]
        .as_str()
        .ok_or("the case names no plugin")?;
    model.run(ModelCommand::SettingsOpen, &json!({}))?;
    match case.list.as_str() {
        "rows" => {
            model.run(ModelCommand::SettingsTabNav, &json!({"page": "browse"}))?;
            let list = model.browse_list()?;
            let position = case.fields["position"].as_u64().ok_or("no position")? as usize;
            let row = list
                .rows
                .get(position)
                .ok_or(format!("찾아보기 shows no row at {position}"))?;
            let drawn = json!({
                "plugin": row.id, "title": row.title, "badges": pairs(&row.badges), "about": row.about,
                "meta": row.meta, "action": [row.action.0, row.action.1],
            });
            for field in ["plugin", "title", "badges", "about", "meta", "action"] {
                if drawn[field] != case.fields[field] {
                    return Err(format!(
                        "{field} is {}, not {}",
                        drawn[field], case.fields[field]
                    ));
                }
            }
            Ok(())
        }
        _ => {
            model.run(ModelCommand::SettingsTabNav, &json!({"page": "browse"}))?;
            model.run(ModelCommand::SettingsTabPlugin, &json!({"plugin": plugin}))?;
            let page = model.catalog_page(plugin)?.ok_or(format!(
                "the page of {plugin} is not the page before installation"
            ))?;
            let needs = match &page.needs {
                Some(needs) => pairs(needs),
                None => json!("없음"),
            };
            let drawn = json!({
                "title": page.title, "badges": pairs(&page.badges), "meta": page.meta, "install": page.install,
                "info": pairs(&page.info), "needs": needs, "note": page.note,
            });
            for field in [
                "title", "badges", "meta", "install", "info", "needs", "note",
            ] {
                if drawn[field] != case.fields[field] {
                    return Err(format!(
                        "{field} is {}, not {}",
                        drawn[field], case.fields[field]
                    ));
                }
            }
            Ok(())
        }
    }
}
