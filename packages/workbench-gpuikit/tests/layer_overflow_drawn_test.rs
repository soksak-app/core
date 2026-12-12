//! The drawing of the overflow of the layer buttons of the status bar (`docs/spec/cases/layer-overflow-drawn.json`,
//! [layers](../../../docs/spec/plugins.md#layers), Status bar overflow drawing): the bar measures each layer button in its forms and the
//! fold button in the fonts of gpuikit, folds them by overflow_layers for the room of the bar and draws the items of the result, as the
//! page and mygo do.

use std::{cell::RefCell, collections::BTreeSet, rc::Rc};

use gpui_kit::{
    Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px,
};
use serde_json::{Value, json};
use soksak_workbench_gpuikit::{
    binder::{Binder, Press},
    components::{FrameLook, Palette, read_font_families},
    components_bars::{WorkStatusBarLayersItem, WorkStatusBarValues, work_status_bar},
    components_binder::Root,
    components_spec::SpecLength,
    declarations::declarations,
    layer_overflow_draw::{Measure, drawn_status, fold_items, others, overflow},
    layer_status::{Drawn, OverflowLayer, overflow_layers},
};

/// Measured is what the bar measured in its frame: the layers with their widths, the width of the running fold and the widths of the
/// button of each layer in the forms title, short and icon.
#[derive(Default)]
struct Measured {
    layers: Vec<OverflowLayer>,
    fold: f64,
    buttons: Vec<(String, [f64; 3])>,
}

/// Bar draws the work status bar with layers at a width whose other items leave the room room for the layer buttons.
struct Bar {
    binder: Rc<Binder>,
    layers: Vec<WorkStatusBarLayersItem>,
    room: f64,
    measured: Rc<RefCell<Measured>>,
}

/// look is the look of the frame chrome of the theme midnight in the dark mode at the text size 13 and no frame factor.
fn look() -> FrameLook {
    FrameLook {
        palette: Palette::declared("midnight", "dark").expect("the theme midnight"),
        size: 13.,
        frame: 1.,
    }
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let look = look();
        let measure = Measure { window, look };
        let mut values = WorkStatusBarValues {
            theme: "t".into(),
            mode: "m".into(),
            ..WorkStatusBarValues::default()
        };
        let gap = f64::from(f32::from(declarations().length("statusbar-gap")));
        let others = others(&measure, &values);
        let width = others.iter().fold(
            self.room + 2. * f64::from(f32::from(declarations().length("statusbar-pad"))),
            |width, other| width + other + gap,
        );
        *self.measured.borrow_mut() = Measured {
            layers: overflow(&measure, &self.layers),
            fold: measure.fold(&soksak_workbench_gpuikit::layer_overflow_draw::fold_label(self.layers.len())),
            buttons: self
                .layers
                .iter()
                .map(|entry| {
                    (
                        entry.tab.to_string(),
                        [measure.button(entry, "title"), measure.button(entry, "short"), measure.button(entry, "icon")],
                    )
                })
                .collect(),
        };
        let (drawn, folds) = drawn_status(&measure, width, &others, self.layers.clone(), &[]);
        values.layers = drawn;
        values.folds = fold_items(&folds);
        let height = declarations().length("statusbar-h");
        let press = |_: &str| -> Press { Rc::new(|_, _| {}) };
        let size = (SpecLength::Px(width as f32), SpecLength::Px(f32::from(height)));
        Root::new(self.binder.clone()).child(
            div()
                .w(px(width as f32 + 100.))
                .flex()
                .flex_col()
                .items_start()
                .child(work_status_bar(&self.binder, size, look.palette.bw, look, values, press)),
        )
    }
}

/// Drawn is what the bar draws: the items in their order, the span of its layer, fold and activity elements, and what it measured.
struct DrawnBar {
    items: Vec<Value>,
    span: f64,
    measured: Measured,
}

/// draw_case draws the bar with the layers of a case at room and reads the items that it draws in their order.
fn draw_case(app: &mut TestAppContext, layers: &[Value], room: f64) -> DrawnBar {
    app.update(gpui_kit::init);
    app.update(|cx| read_font_families(cx));
    let binder = Rc::new(Binder::default());
    let measured = Rc::new(RefCell::new(Measured::default()));
    let entries: Vec<WorkStatusBarLayersItem> = layers
        .iter()
        .map(|layer| WorkStatusBarLayersItem {
            tab: layer["tab"].as_str().expect("a tab").to_string().into(),
            plugin: "p".into(),
            title: layer["title"].as_str().expect("a title").to_string().into(),
            activity: layer["activity"].as_str().expect("an activity").to_string().into(),
            ..WorkStatusBarLayersItem::default()
        })
        .collect();
    let (_, cx) = app.add_window_view({
        let (binder, measured) = (binder.clone(), measured.clone());
        move |_, _| Bar { binder, layers: entries, room, measured }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let measured = measured.take();
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    let (mut left, mut right) = (f64::MAX, 0f64);
    let mut items = Vec::new();
    for element in binder.tree() {
        let Some(bounds) = element.bounds else { continue };
        let (x, w) = (f64::from(f32::from(bounds.origin.x)), f64::from(f32::from(bounds.size.width)));
        match element.name.as_ref() {
            "core.statusbar.layer" => {
                // The form is what the element draws: the width of the button in the title, short or icon form.
                let widths = measured
                    .buttons
                    .iter()
                    .find(|(tab, _)| *tab == element.item.as_ref())
                    .map(|(_, widths)| *widths)
                    .expect("a measured layer");
                let form = if near(w, widths[2]) {
                    "icon"
                } else if near(w, widths[1]) && !near(widths[1], widths[0]) {
                    "short"
                } else {
                    assert!(near(w, widths[0]), "the layer button {} is {w} wide, none of its widths {widths:?}", element.item);
                    "title"
                };
                items.push(json!({"name": "core.statusbar.layer", "key": element.item.to_string(), "form": form}));
            }
            "core.statusbar.fold" => {
                let label = element.facts.text.clone().expect("the label of the fold button");
                let counts: Vec<usize> = label
                    .split(|character: char| !character.is_ascii_digit())
                    .filter(|part| !part.is_empty())
                    .map(|part| part.parse().expect("a count"))
                    .collect();
                items.push(match element.item.as_ref() {
                    "lump" => json!({"name": "core.statusbar.lump", "key": "lump", "attention": counts[0], "count": counts[0] + counts[1]}),
                    _ => json!({"name": "core.statusbar.fold", "key": "fold", "count": counts[0]}),
                });
            }
            "core.activity.layer" => {}
            _ => continue,
        }
        left = left.min(x);
        right = right.max(x + w);
    }
    DrawnBar { items, span: (right - left).max(0.), measured }
}

/// expected returns the items of overflow_layers for the measured widths at room, as the drawn items name them.
fn expected(measured: &Measured, room: f64) -> Vec<Value> {
    let gap = f64::from(f32::from(declarations().length("statusbar-gap")));
    overflow_layers(&measured.layers, room, gap, measured.fold)
        .into_iter()
        .map(|item| match item {
            Drawn::Button { tab, form } => json!({"name": "core.statusbar.layer", "key": tab, "form": form}),
            Drawn::Fold(tabs) => json!({"name": "core.statusbar.fold", "key": "fold", "count": tabs.len()}),
            Drawn::Lump { tabs, attention } => {
                json!({"name": "core.statusbar.lump", "key": "lump", "attention": attention, "count": tabs.len()})
            }
        })
        .collect()
}

#[gpui_kit::test]
// contract: layer-overflow-drawn.every-case
fn every_case_of_layer_overflow_drawn_draws_the_layer_buttons_of_the_bar_for_its_room(app: &mut TestAppContext) {
    let path = format!("{}/../../docs/spec/cases/layer-overflow-drawn.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let file: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
    for case in file["cases"].as_array().expect("the cases") {
        let layers = case["layers"].as_array().expect("the layers of a case");
        if case["bands"] != json!(true) {
            let room = case["room"].as_f64().expect("a room");
            let drawn = draw_case(app, layers, room);
            assert_eq!(Value::Array(drawn.items), case["returns"], "{}", case["name"]);
            continue;
        }
        // Each band of the steps: from the widest room down, the least room at which the result changes.
        let probe = draw_case(app, layers, 4000.).measured;
        let mut forms = BTreeSet::new();
        for room in (0..=4000).rev().map(f64::from) {
            let want = expected(&probe, room);
            if room > 0. && want == expected(&probe, room - 1.) {
                continue;
            }
            let drawn = draw_case(app, layers, room);
            assert_eq!(drawn.items, want, "{} at {room}", case["name"]);
            let lump = want.last().is_some_and(|item| item["name"] == "core.statusbar.lump");
            assert!(lump || drawn.span <= room + 0.5, "{} at {room}: the drawn items span {}", case["name"], drawn.span);
            for item in &want {
                forms.insert(item["form"].as_str().or(item["name"].as_str()).expect("a form or a name").to_string());
            }
        }
        let want: BTreeSet<String> =
            ["core.statusbar.fold", "core.statusbar.lump", "icon", "short", "title"].map(String::from).into();
        assert_eq!(forms, want, "{}", case["name"]);
    }
}
