//! The layers of the status bar ([layers](../../../docs/spec/plugins.md#layers), Status bar): a layer that is shown or whose activity is
//! `attention`, `running` or `failed` keeps a button of its own, and the other layers, the idle layers, fold into the waiting button of
//! their room, the home of a layer, the layers without a home forming one more room. The page and mygo fold the layers alike
//! (`docs/spec/cases/layer-status.json`).

/// FoldableLayer is what the folding reads of an entry of `core.layers`: its tab, whether it is shown, its home and its activity.
#[derive(Clone, Debug, PartialEq)]
pub struct FoldableLayer {
    pub tab: String,
    pub shown: bool,
    pub home: Option<String>,
    pub activity: Option<String>,
}

/// FoldedRoom is a room of idle layers: the home of its layers or None, and the layers in the order of `core.layers`.
#[derive(Clone, Debug, PartialEq)]
pub struct FoldedRoom {
    pub room: Option<String>,
    pub layers: Vec<FoldableLayer>,
}

/// Folded is what the status bar draws of the layers: the layers that keep a button of their own and the rooms of the idle layers.
#[derive(Clone, Debug, PartialEq)]
pub struct Folded {
    pub layers: Vec<FoldableLayer>,
    pub rooms: Vec<FoldedRoom>,
}

/// BUSY are the activities that keep the button of a hidden layer.
const BUSY: [&str; 3] = ["attention", "running", "failed"];

/// idle returns whether layer is idle: hidden and with the activity idle or none.
pub fn idle(layer: &FoldableLayer) -> bool {
    !layer.shown
        && !layer
            .activity
            .as_deref()
            .is_some_and(|activity| BUSY.contains(&activity))
}

/// fold_layers folds layers, the entries of `core.layers` in their order, into the layers that keep a button of their own and the rooms
/// of the idle layers, in the order in which the first idle layer of each room stands in layers.
pub fn fold_layers(layers: &[FoldableLayer]) -> Folded {
    let mut folded = Folded {
        layers: Vec::new(),
        rooms: Vec::new(),
    };
    for layer in layers {
        if !idle(layer) {
            folded.layers.push(layer.clone());
            continue;
        }
        match folded.rooms.iter_mut().find(|room| room.room == layer.home) {
            Some(room) => room.layers.push(layer.clone()),
            None => folded.rooms.push(FoldedRoom {
                room: layer.home.clone(),
                layers: vec![layer.clone()],
            }),
        }
    }
    folded
}

/// room_name returns the text of a room in a refusal: its home, or `null` for the layers without a home.
pub fn room_name(room: Option<&str>) -> &str {
    // default: the room None is the room of the layers without a home, which a refusal names null.
    room.unwrap_or("null")
}

/// OverflowLayer is a layer button that keeps a button of its own, with the widths of its button with its full title, its elided title
/// and its icon only.
#[derive(Clone, Debug, PartialEq)]
pub struct OverflowLayer {
    pub tab: String,
    pub activity: Option<String>,
    pub title: f64,
    pub short: f64,
    pub icon: f64,
}

/// Drawn is a drawn item of the layer buttons: the button of a tab in its form (`title`, `short` or `icon`), the running fold of its tabs, or the
/// attention and running lump of every tab with the count of attention.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    Button { tab: String, form: &'static str },
    Fold(Vec<String>),
    Lump { tabs: Vec<String>, attention: usize },
}

/// priority returns the priority of a layer button by its activity: attention first, then running, then failed, then the others.
fn priority(layer: &OverflowLayer) -> usize {
    ["attention", "running", "failed"]
        .iter()
        .position(|activity| layer.activity.as_deref() == Some(activity))
        // default: an activity that is none of attention, running and failed, or none, has the lowest priority, 3.
        .unwrap_or(3)
}

/// attention returns whether the layer button needs the person.
fn attention(layer: &OverflowLayer) -> bool {
    layer.activity.as_deref() == Some("attention")
}

/// width returns the width of the button of layer in form.
fn width(layer: &OverflowLayer, form: &str) -> f64 {
    match form {
        "title" => layer.title,
        "short" => layer.short,
        _ => layer.icon,
    }
}

/// overflow_layers returns the drawn items of the layer buttons of the status bar for its room
/// ([layers](../../../docs/spec/plugins.md#layers), Status bar overflow): layers keep a button of their own in the order of
/// `core.layers`, room is the width that the other items leave, gap the gap between two items, and fold the width of the button
/// the running fold; the attention and running lump is the last step, drawn whatever its width. Each step is taken only while the
/// step before does not fit.
pub fn overflow_layers(layers: &[OverflowLayer], room: f64, gap: f64, fold: f64) -> Vec<Drawn> {
    // The buttons stand in the order of their priority, and in the order of `core.layers` within one priority.
    let mut sorted = layers.to_vec();
    sorted.sort_by_key(priority);
    if sorted.is_empty() {
        return Vec::new();
    }
    let fits = |widths: &[f64]| {
        widths.iter().sum::<f64>() + gap * widths.len().saturating_sub(1) as f64 <= room
    };
    let drawn = |forms: &[&'static str]| {
        sorted
            .iter()
            .zip(forms)
            .map(|(layer, form)| Drawn::Button {
                tab: layer.tab.clone(),
                form,
            })
            .collect::<Vec<_>>()
    };
    for form in ["title", "short"] {
        let widths: Vec<f64> = sorted.iter().map(|layer| width(layer, form)).collect();
        if fits(&widths) {
            return drawn(&vec![form; sorted.len()]);
        }
    }
    // The buttons that need no person, from the lowest priority up, show their icons, then fold into the running
    // fold; a button of attention keeps its elided title.
    let rest: Vec<usize> = (0..sorted.len())
        .filter(|index| !attention(&sorted[*index]))
        .collect();
    let kept = |layer: &OverflowLayer| if attention(layer) { "short" } else { "icon" };
    for count in 1..=rest.len() {
        let icons = &rest[rest.len() - count..];
        let forms: Vec<&'static str> = (0..sorted.len())
            .map(|index| {
                if icons.contains(&index) {
                    "icon"
                } else {
                    "short"
                }
            })
            .collect();
        let widths: Vec<f64> = sorted
            .iter()
            .zip(&forms)
            .map(|(layer, form)| width(layer, form))
            .collect();
        if fits(&widths) {
            return drawn(&forms);
        }
    }
    for count in 1..=rest.len() {
        let folded = &rest[rest.len() - count..];
        let (mut items, mut widths, mut tabs) = (Vec::new(), Vec::new(), Vec::new());
        for (index, layer) in sorted.iter().enumerate() {
            if folded.contains(&index) {
                tabs.push(layer.tab.clone());
                continue;
            }
            items.push(Drawn::Button {
                tab: layer.tab.clone(),
                form: kept(layer),
            });
            widths.push(width(layer, kept(layer)));
        }
        widths.push(fold);
        if fits(&widths) {
            items.push(Drawn::Fold(tabs));
            return items;
        }
    }
    vec![Drawn::Lump {
        tabs: sorted.iter().map(|layer| layer.tab.clone()).collect(),
        attention: sorted.iter().filter(|layer| attention(layer)).count(),
    }]
}
