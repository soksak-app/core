//! The shared cases of the colors of a theme swatch (`docs/spec/cases/settings-theme-swatch-tokens.json`,
//! [theme](../../../docs/spec/settings.md#theme)) run against the colors that the swatch of the settings tab draws with
//! (`swatch_colors`): each case is one named test that gives the palette of the theme of the window and of the theme of the swatch in
//! its scheme, and each part is the value of its token in the theme of `workbench.json`.

mod support;

use std::sync::Arc;

use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::Value;
use soksak_workbench_gpuikit::{
    components::Palette, components_settings::swatch_colors, declarations::declarations,
};
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-theme-swatch-tokens.json";
    let lists = [List {
        name: "cases",
        fields: &["window", "swatch", "scheme"],
    }];
    let trials = match load(path, &lists, &["parts"]) {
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
                        colors_of_the_case(&file.shared["parts"], &file.cases[index])
                            .map_err(Failed::from)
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

/// colors_of_the_case gives the colors of the swatch of case and compares each part with the value of its token in parts: a part of
/// the chosen swatch in the theme of the window, a part of the preview in the theme of the swatch.
// contract: settings.theme.swatch-takes-the-tokens
fn colors_of_the_case(parts: &Value, case: &Case) -> Result<(), String> {
    let text = |name: &str| {
        case.fields[name]
            .as_str()
            .ok_or_else(|| format!("the {name} of the case is no text"))
    };
    let (window, swatch, scheme) = (text("window")?, text("swatch")?, text("scheme")?);
    let colors = swatch_colors(
        &Palette::declared(window, scheme)?,
        &Palette::declared(swatch, scheme)?,
    );
    let drawn = [
        ("preview", colors.preview),
        ("preview-edge", colors.preview_edge),
        ("rail", colors.rail),
        ("card", colors.card),
        ("card-edge", colors.card_edge),
        ("dot", colors.dot),
        ("chosen-edge", colors.chosen_edge),
        ("chosen-fill", colors.chosen_fill),
    ];
    let parts = parts.as_object().ok_or("the parts are no object")?;
    if parts.len() != drawn.len() {
        return Err(format!(
            "the swatch draws {} parts, the case gives {parts:?}",
            drawn.len()
        ));
    }
    for (part, color) in drawn {
        let token = parts
            .get(part)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("the case gives no token of {part}"))?;
        let theme = if part.starts_with("chosen-") {
            window
        } else {
            swatch
        };
        let want = gpui_kit::rgba(declarations().theme_color(theme, scheme, token)?);
        if color != want {
            return Err(format!("{part} is {color:?}, not the {token} {want:?}"));
        }
    }
    Ok(())
}
