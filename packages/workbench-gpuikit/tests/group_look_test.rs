//! The shared cases of the colors of a group card (`docs/spec/cases/group-look.json`,
//! [drawing](../../../docs/spec/groups.md#drawing)) run against the colors that the gpuikit workbench draws a group card in: each case
//! is one named test that compares the colors of `GroupColors::of` for the tokens, the level, the seam, the fade and owned of the case with
//! the colors of the case.

mod support;

use std::sync::Arc;

use gpui_kit::Rgba;
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    components::hex,
    components_cards::{GroupColors, GroupTokens},
};
use support::cases::{Case, List, load};

// contract: groups.look-by-the-shared-cases
fn main() {
    let arguments = Arguments::from_args();
    let path = "group-look.json";
    let lists = [List {
        name: "cases",
        fields: &["tokens", "level", "seam", "fade", "owned", "returns"],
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
                        colors_of_the_case(&file.cases[index]).map_err(Failed::from)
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

/// text returns the notation `#rrggbb` of the opaque color, each channel of eight bits rounded.
fn text(color: Rgba) -> String {
    let eight = |channel: f32| (channel * 255.).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        eight(color.r),
        eight(color.g),
        eight(color.b)
    )
}

/// colors_of_the_case compares the colors of a group card for the tokens, the level, the seam and the fade of case with the colors
/// that the case returns.
fn colors_of_the_case(case: &Case) -> Result<(), String> {
    let token = |name: &str| {
        let value = case.fields["tokens"][name]
            .as_str()
            .ok_or_else(|| format!("the token {name} of the case is no text"))?;
        hex(value)
    };
    let tokens = GroupTokens {
        bg: token("bg")?,
        card: token("card")?,
        edge: token("edge")?,
        rule: token("rule")?,
        rail: token("rail")?,
    };
    let level = case.fields["level"]
        .as_i64()
        .and_then(|level| i32::try_from(level).ok())
        .ok_or("the level of the case is no integer")?;
    let seam = case.fields["seam"]
        .as_bool()
        .ok_or("the seam of the case is no boolean")?;
    let fade = case.fields["fade"]
        .as_f64()
        .ok_or("the fade of the case is no number")?;
    let owned = case.fields["owned"]
        .as_bool()
        .ok_or("the owned of the case is no boolean")?;
    let colors = GroupColors::of(tokens, level, seam, fade, owned);
    let actual = json!({
        "head": text(colors.head),
        "line": text(colors.line),
        "body": text(colors.body),
        "frame": text(colors.frame),
    });
    let expected: &Value = &case.fields["returns"];
    match &actual == expected {
        true => Ok(()),
        false => Err(format!("the colors are {actual}, not {expected}")),
    }
}
