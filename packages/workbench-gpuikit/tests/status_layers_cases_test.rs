//! The shared cases of the layer icons of the status bar (`docs/spec/cases/status-layers.json`,
//! [layer icons](../../../docs/spec/external-sidebars.md#layer-icons)) run against the layer icons of the gpuikit workbench: each case
//! is one named test that compares what [`layer_icons`] gives with the case.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::status_layers::{Form, LayerIcons, StatusLayer, layer_icons};
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "status-layers.json";
    let lists = [List {
        name: "cases",
        fields: &["layers", "widths", "chips", "gap", "width", "returns"],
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

/// text reads an optional text member of a layer: a text, or `null`.
fn text(layer: &Value, name: &str) -> Result<Option<String>, String> {
    match &layer[name] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        other => Err(format!("{name} is neither a text nor null: {other}")),
    }
}

/// layers reads the layers of a case.
fn layers(case: &Case) -> Result<Vec<StatusLayer>, String> {
    let layers = case.fields["layers"]
        .as_array()
        .ok_or_else(|| format!("{}: layers is not a list", case.name))?;
    layers
        .iter()
        .map(|layer| {
            Ok(StatusLayer {
                tab: layer["tab"]
                    .as_str()
                    .ok_or("tab is not a text")?
                    .to_string(),
                title: layer["title"]
                    .as_str()
                    .ok_or("title is not a text")?
                    .to_string(),
                shown: layer["shown"].as_bool().ok_or("shown is not a boolean")?,
                activity: text(layer, "activity")?,
                note: text(layer, "note")?,
                since: layer["since"]
                    .as_u64()
                    .ok_or("since is not a whole number")?,
                room: text(layer, "room")?,
            })
        })
        .collect()
}

/// given writes what the layer icons give in the form of the returns of a case.
fn given(icons: &LayerIcons) -> Value {
    json!({
        "stage": icons.stage.name(),
        "icons": icons.icons.iter().map(|icon| json!({"tab": icon.tab, "form": icon.form.name()})).collect::<Vec<_>>(),
        "more": icons.more.as_ref().map(|more| json!({"text": more.text, "alert": more.alert, "tabs": more.tabs})),
        "idle": icons.idle.as_ref().map(|idle| json!({
            "text": idle.text,
            "rooms": idle.rooms.iter().map(|room| json!({"room": room.room, "tabs": room.tabs})).collect::<Vec<_>>(),
        })),
    })
}

/// checked runs case through the layer icons and compares what they give with the returns of the case.
fn checked(case: &Case) -> Result<(), String> {
    let fields = &case.fields;
    let number = |name: &str| {
        fields[name]
            .as_f64()
            .map(|value| value as f32)
            .ok_or_else(|| format!("{}: {name} is not a number", case.name))
    };
    let missing = std::cell::RefCell::new(None);
    let icon = |tab: &str, form: Form| {
        fields["widths"][tab][form.name()].as_f64().map_or_else(
            || {
                missing.replace(Some(format!(
                    "the case gives no width of the {} icon of {tab}",
                    form.name()
                )));
                0.
            },
            |width| width as f32,
        )
    };
    let chip = |text: &str| {
        fields["chips"][text].as_f64().map_or_else(
            || {
                missing.replace(Some(format!("the case gives no width of the chip {text}")));
                0.
            },
            |width| width as f32,
        )
    };
    let icons = layer_icons(&layers(case)?, icon, chip, number("gap")?, number("width")?);
    if let Some(error) = missing.take() {
        return Err(format!("{}: {error}", case.name));
    }
    let given = given(&icons);
    if given != fields["returns"] {
        return Err(format!(
            "{}: the layer icons give {given}, not {}",
            case.name, fields["returns"]
        ));
    }
    Ok(())
}
