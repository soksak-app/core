//! The shared cases of the select of a plugin setting with a category (`docs/spec/cases/settings-category-select.json`,
//! [plugins](../../../docs/spec/settings.md#plugins)) run against the model of the gpuikit workbench: each case is one named test in a
//! window that loaded the plugins of the file and stored the common settings of the case, and the choices of the select of the key,
//! in order as [value, text], and the text of its box, the text of the choice of its value, are compared with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{settings_tab_view::category_choices, shell::Model};
use support::cases::{Case, CaseFile, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-category-select.json";
    let lists = [List {
        name: "cases",
        fields: &["common", "options", "shown"],
    }];
    let trials = match load(path, &lists, &["plugins", "key"]) {
        Ok(file) => {
            let file = Arc::new(file);
            (0..file.cases.len())
                .map(|index| {
                    let file = file.clone();
                    let name = format!("{path}: {}", file.cases[index].name);
                    Trial::test(name, move || {
                        lists_its_choices(&file, &file.cases[index]).map_err(Failed::from)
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

/// lists_its_choices compares the choices and the shown text of the select of the key of file, in a window that loaded the plugins of
/// file and stored the common settings of case, with the case.
// contract: settings.plugins.category-select-lists-the-prompt
fn lists_its_choices(file: &CaseFile, case: &Case) -> Result<(), String> {
    let plugins = file.shared["plugins"]
        .as_array()
        .ok_or("settings-category-select.json: plugins is not a list")?;
    let key = file.shared["key"]
        .as_str()
        .ok_or("settings-category-select.json: key is no text")?;
    let environment = json!({
        "workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}},
        "settings": {},
    });
    let mut model = Model::declared("main", &environment, plugins)?;
    for (stored, value) in case.fields["common"]
        .as_object()
        .ok_or("the common settings of the case are no object")?
    {
        let change =
            model.setting_change(&json!({"key": stored, "value": value, "scope": "common"}))?;
        model.apply_setting(change)?;
    }
    let (plugin, setting) = key.split_once('.').ok_or("the key names no plugin")?;
    let category = plugins
        .iter()
        .filter(|manifest| manifest["id"] == plugin)
        .flat_map(|manifest| manifest["settings"].as_array().into_iter().flatten())
        .flat_map(|page| page["sections"].as_array().into_iter().flatten())
        .flat_map(|section| section["items"].as_array().into_iter().flatten())
        .find(|item| item["key"] == setting)
        .and_then(|item| item["category"].as_str())
        .ok_or(format!(
            "no item of {plugin} stores {setting} with a category"
        ))?;
    let value = model.applied(key).0;
    let choices = category_choices(&model.plugins, category, &value);
    let listed: Vec<Value> = choices
        .iter()
        .map(|(value, text)| json!([value, text]))
        .collect();
    if Value::Array(listed.clone()) != case.fields["options"] {
        return Err(format!(
            "the select of {key} lists {listed:?}, not {}",
            case.fields["options"]
        ));
    }
    let now = match &value {
        Value::Null => String::new(),
        Value::String(id) => id.clone(),
        other => other.to_string(),
    };
    let shown = choices
        .iter()
        .find(|(choice, _)| *choice == now)
        .map(|(_, text)| text.as_str());
    match shown == case.fields["shown"].as_str() {
        true => Ok(()),
        false => Err(format!(
            "the box of {key} shows {shown:?}, not {}",
            case.fields["shown"]
        )),
    }
}
