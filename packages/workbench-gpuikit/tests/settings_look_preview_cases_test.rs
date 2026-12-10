//! The shared cases of the look preview (`docs/spec/cases/settings-look-preview.json`, [look](../../../docs/spec/settings.md#look)) run
//! against the settings tab of the gpuikit shell: each case is one named test that compares the sample cards that the look page draws,
//! `preview_cards` of the settings tab, with the cards of the case, and checks that the look page of a window with the default settings
//! paints the name of each card and the text of each span in their order.

mod support;

use std::{rc::Rc, sync::Arc};

use gpui_kit::{TestAppContext, VisualTestContext, base::test_support, size};
use libtest_mimic::{Arguments, Failed, Trial};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::Binder,
    components_settings::PreviewTone,
    host_calls::Calls,
    registry::answer,
    settings_tab_view::preview_cards,
    shell::{Model, Shell},
};
use support::cases::{Case, List, load};

fn main() {
    let arguments = Arguments::from_args();
    let path = "settings-look-preview.json";
    let lists = [List {
        name: "cases",
        fields: &["cards"],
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
                        draws_its_cards(&file.cases[index]).map_err(Failed::from)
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

/// host returns the calls of a host that answers the appearance of the system dark; the look page calls no other host call.
fn host() -> Calls {
    Arc::new(move |name, argument| match name {
        // The host holds the theme that the workbench sends before a placement and answers null.
        "setTheme" => Ok(Value::Null),
        "appearance" if argument.is_null() => Ok(json!({"mode": "dark"})),
        "appUpdateState" if argument.is_null() => {
            Ok(json!({"version": "1.0.0", "available": null}))
        }
        // The tab state store that the window reads when it opens is empty.
        "workspace" if argument["kind"] == "tabState" => Ok(Value::Null),
        // The tab files that the window lists when it opens are none.
        "workspace" if argument["kind"] == "tabFiles" => Ok(json!([])),
        _ => Err(format!(
            "the look page calls no host call {name} {argument}"
        )),
    })
}

/// tone returns the name of the tone of a span in the case file.
fn tone(tone: PreviewTone) -> &'static str {
    match tone {
        PreviewTone::Plain => "plain",
        PreviewTone::Bold => "bold",
        PreviewTone::Accent => "accent",
    }
}

/// draws_its_cards compares the sample cards of the look page with the cards of case, and checks that the look page of a window with
/// the default settings paints the head of each card and the text of each span in their order.
// contract: settings.look.preview-draws-the-sample-cards
fn draws_its_cards(case: &Case) -> Result<(), String> {
    let cards: Value = preview_cards()
        .into_iter()
        .map(|card| {
            json!({
                "head": card.name.as_ref(),
                "lines": card.lines.iter().map(|spans| {
                    spans.iter().map(|(text, kind)| json!([text.as_ref(), tone(*kind)])).collect::<Vec<_>>()
                }).collect::<Vec<_>>(),
            })
        })
        .collect();
    if cards != case.fields["cards"] {
        return Err(format!(
            "the look page draws the cards {cards}, not {}",
            case.fields["cards"]
        ));
    }
    let model = Model::declared(
        "main",
        &json!({"workspace": {"focus": "main", "grid": {"root": {"card": "main", "tabs": []}}}}),
        &[],
    )?;
    let mut app = TestAppContext::single();
    app.update(gpui_kit::init);
    let binder = Rc::new(Binder::default());
    let (shell, cx) = app.add_window_view({
        let binder = binder.clone();
        move |window, cx| Shell::new(binder, model, host(), window, cx)
    });
    cx.simulate_resize(size(gpui_kit::px(1200.), gpui_kit::px(2000.)));
    redraw(cx);
    press(&binder, cx, "core.chrome.settings", 0)?;
    let page = cx.update(|_, cx| shell.read(cx).model().settings.page.clone());
    if page != "look" {
        return Err(format!("the settings tab opens the page {page}, not look"));
    }
    let painted: Vec<String> = cx.update(|window, _| {
        test_support::texts(window)
            .into_iter()
            .map(|text| text.text().to_string())
            .collect()
    });
    let want: Vec<String> = case.fields["cards"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|card| {
            std::iter::once(card["head"].as_str().unwrap_or_default().to_string()).chain(
                card["lines"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|line| line.as_array().into_iter().flatten())
                    .map(|span| span[0].as_str().unwrap_or_default().to_string()),
            )
        })
        .collect();
    let mut rest = painted.iter();
    for text in &want {
        if !rest.any(|each| each == text) {
            return Err(format!(
                "the look page paints no {text:?} after the texts before it; it paints {painted:?}"
            ));
        }
    }
    Ok(())
}

/// press clicks the element of name at index in the last frame through the binder and draws the next frame.
fn press(
    binder: &Binder,
    cx: &mut VisualTestContext,
    name: &str,
    index: usize,
) -> Result<(), String> {
    cx.update(|window, cx| {
        answer(
            binder,
            "element.act",
            &json!({"name": name, "index": index, "action": "click"}),
            window,
            cx,
        )
    })
    .map_err(|error| format!("pressing {name} {index}: {error:?}"))?;
    redraw(cx);
    Ok(())
}

/// redraw runs the pending work of the window and draws the next frame.
fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx)
    });
}
