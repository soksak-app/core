//! The drawing of the overflow of the layer buttons of the status bar ([layers](../../../docs/spec/plugins.md#layers), Status bar overflow
//! drawing): the bar measures each layer button in its forms and the fold button in the fonts of the window, takes the room that its
//! other items leave and draws the items of [overflow_layers], as the page and mygo do (`docs/spec/cases/layer-overflow-drawn.json`).

use gpui_kit::{Pixels, SharedString, Window};

use crate::components::{FontStack, FrameLook, held_font};
use crate::components_bars::{
    WorkStatusBarFoldsItem, WorkStatusBarLayersItem, WorkStatusBarRoomsItem, WorkStatusBarValues,
};
use crate::declarations::declarations;
use crate::layer_status::{Drawn, OverflowLayer, overflow_layers};

/// DrawnFold is a fold button that the status bar draws: its kind, fold for the running fold and lump for the attention and running
/// lump, its label, whether it is drawn in warn, and the tabs that it folds in the order of the steps.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnFold {
    pub kind: &'static str,
    pub label: String,
    pub attention: bool,
    pub tabs: Vec<String>,
}

/// fold_label returns the label of the running fold of count buttons.
pub fn fold_label(count: usize) -> String {
    format!("진행 +{count}")
}

/// lump_label returns the label of the attention and running lump of count buttons, attention of them of attention.
pub fn lump_label(attention: usize, count: usize) -> String {
    format!("확인 {attention} · 진행 +{}", count - attention)
}

/// Measure gives the widths of the items of the status bar as the generated bar lays them out in a window.
pub struct Measure<'a> {
    pub window: &'a Window,
    pub look: FrameLook,
}

/// points returns the chrome length name in points.
fn points(name: &str) -> f64 {
    f64::from(f32::from(declarations().length(name)))
}

impl Measure<'_> {
    /// text returns the width of text at the size of the bar in the font stack in the weight regular.
    pub fn text(&self, text: &str, stack: &FontStack) -> f64 {
        let (family, fallbacks) = held_font(stack);
        let mut run = self.window.text_style().to_run(text.len());
        run.font.family = family;
        run.font.fallbacks = Some(fallbacks);
        run.font.weight = self.look.weight("weight-regular");
        let line = self.window.text_system().layout_line(
            text,
            declarations().length("statusbar-text"),
            &[run],
            None,
        );
        // A text element lays out at the whole points above the width of its line.
        f64::from(f32::from(line.width.ceil()))
    }

    /// mono returns the width of text in the mono font of the bar.
    pub fn mono(&self, text: &str) -> f64 {
        self.text(text, &FontStack::declared(declarations().token("ui-mono-font")))
    }

    /// step returns the step name of the scale at no frame factor, as the bar draws its parts.
    fn step(&self, name: &str) -> f64 {
        f64::from(f32::from(self.look.unframed().step(name)))
    }

    /// button returns the width of the layer button of entry in form: its icon box, and for title and short the gap and the title, cut
    /// at w-layer-short for short.
    pub fn button(&self, entry: &WorkStatusBarLayersItem, form: &str) -> f64 {
        let label = if entry.title.is_empty() { &entry.plugin } else { &entry.title };
        let mut width = points("statusbar-text");
        if form != "icon" {
            let title = self.text(label, &self.look.palette.font_token("font"));
            let title = match form {
                "short" => title.min(self.step("w-layer-short")),
                _ => title,
            };
            width += self.step("u-2") + title;
        }
        width
    }

    /// layer returns the width that the layer button of entry takes in form: its button, and the icon of its activity before it with
    /// the bar gap between them while it has an activity.
    pub fn layer(&self, entry: &WorkStatusBarLayersItem, form: &str) -> f64 {
        let mark = match entry.activity.is_empty() {
            true => 0.,
            false => points("statusbar-text") * f64::from(declarations().unit("activity-icon-em", "em")) + points("statusbar-gap"),
        };
        self.button(entry, form) + mark
    }

    /// fold returns the width of a fold button of label: its text, its padding u-4 and its border at each side.
    pub fn fold(&self, label: &str) -> f64 {
        self.mono(label) + 2. * self.step("u-4") + 2. * f64::from(f32::from(self.look.palette.bw))
    }
}

/// others returns the widths of the items of the work status bar other than its layer, fold and waiting buttons, in the order of the
/// bar: the home button, the project while it has one, the cards, the theme, the spacer and the key hint while it has a key.
pub fn others(measure: &Measure, values: &WorkStatusBarValues) -> Vec<f64> {
    let mut others = vec![measure.mono("홈")];
    if !values.project.is_empty() {
        others.push(measure.mono(&values.project));
    }
    others.push(measure.mono(&format!("카드 {}", values.cards)));
    others.push(measure.mono(&format!("{} · {}", values.theme, values.mode)));
    others.push(0.);
    if !values.settings_key.is_empty() {
        others.push(measure.mono(&format!("{} 설정", values.settings_key)));
    }
    others
}

/// overflow returns the layers of layers with their measured widths, as [overflow_layers] takes them.
pub fn overflow(measure: &Measure, layers: &[WorkStatusBarLayersItem]) -> Vec<OverflowLayer> {
    layers
        .iter()
        .map(|entry| OverflowLayer {
            tab: entry.tab.to_string(),
            activity: (!entry.activity.is_empty()).then(|| entry.activity.to_string()),
            title: measure.layer(entry, "title"),
            short: measure.layer(entry, "short"),
            icon: measure.layer(entry, "icon"),
        })
        .collect()
}

/// drawn_status returns the layer buttons that the bar of width draws in their order and form, and its fold buttons, from layers, the
/// layers that keep a button of their own in the order of `core.layers`. The room is the width of the bar less its padding, its other
/// items and the bar gap beside each of them; rooms are the waiting buttons, which stand after the layer buttons.
pub fn drawn_status(
    measure: &Measure,
    width: f64,
    others: &[f64],
    layers: Vec<WorkStatusBarLayersItem>,
    rooms: &[WorkStatusBarRoomsItem],
) -> (Vec<WorkStatusBarLayersItem>, Vec<DrawnFold>) {
    if layers.is_empty() {
        return (layers, Vec::new());
    }
    let gap = points("statusbar-gap");
    let waiting: Vec<f64> = rooms.iter().map(|room| measure.mono(&format!("대기 {}", room.count))).collect();
    // Each other item takes its width and the gap after it; the layer buttons take the gap after the last of them.
    let room = others.iter().chain(&waiting).fold(width - 2. * points("statusbar-pad"), |room, item| room - item - gap);
    let fold = measure.fold(&fold_label(layers.len()));
    let mut drawn = Vec::new();
    let mut folds = Vec::new();
    for item in overflow_layers(&overflow(measure, &layers), room, gap, fold) {
        match item {
            Drawn::Button { tab, form } => {
                if let Some(entry) = layers.iter().find(|entry| entry.tab.as_ref() == tab) {
                    drawn.push(WorkStatusBarLayersItem { form: SharedString::from(form), ..entry.clone() });
                }
            }
            Drawn::Fold(tabs) => folds.push(DrawnFold { kind: "fold", label: fold_label(tabs.len()), attention: false, tabs }),
            Drawn::Lump { tabs, attention } => {
                folds.push(DrawnFold { kind: "lump", label: lump_label(attention, tabs.len()), attention: true, tabs })
            }
        }
    }
    (drawn, folds)
}

/// fold_items returns the fold buttons as the values of the bar.
pub fn fold_items(folds: &[DrawnFold]) -> Vec<WorkStatusBarFoldsItem> {
    folds
        .iter()
        .map(|fold| WorkStatusBarFoldsItem {
            kind: fold.kind.into(),
            label: fold.label.clone().into(),
            attention: fold.attention,
        })
        .collect()
}

/// width_of returns the width in points of a length.
pub fn width_of(length: Pixels) -> f64 {
    f64::from(f32::from(length))
}
