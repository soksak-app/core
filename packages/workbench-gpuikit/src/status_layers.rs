//! The layer icons of the status bar ([layer icons](../../../docs/spec/external-sidebars.md#layer-icons)): which layers of the shown
//! space have an icon of their own, in which order and in which form, and which fold into the more chip of the folded icons, the one
//! chip of every icon and the idle chip, for the room of the bar. The workbench measures the forms and the chips and draws what [`layer_icons`] returns.
//! `docs/spec/cases/status-layers.json` holds the shared cases, which `packages/workbench/status-layers.js` and
//! `packages/workbench-mygo/src/status_layers.go` run too.

/// A layer of the shown space as the status bar reads it: its tab, the title of the tab, whether it is shown, the activity and the
/// note of its tab, `since`, the order in which the workbench received the change of its activity to running (a larger number is
/// later), and `room`, the name of the outermost group card that holds its home card.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusLayer {
    pub tab: String,
    pub title: String,
    pub shown: bool,
    pub activity: Option<String>,
    pub note: Option<String>,
    pub since: u64,
    pub room: Option<String>,
}

/// The form of an expanded icon: in full, with the title in an ellipsis and no small text, or the plugin icon and the dot only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Full,
    Short,
    Icon,
}

impl Form {
    /// The name of the form in the shared cases.
    pub fn name(self) -> &'static str {
        match self {
            Form::Full => "full",
            Form::Short => "short",
            Form::Icon => "icon",
        }
    }
}

/// The stage of the bar: every icon in full, step 1, step 2 or step 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Wide,
    Short,
    Fold,
    One,
}

impl Stage {
    /// The name of the stage in the shared cases.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Wide => "wide",
            Stage::Short => "short",
            Stage::Fold => "fold",
            Stage::One => "one",
        }
    }
}

/// An expanded icon: its tab and its form.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerIcon {
    pub tab: String,
    pub form: Form,
}

/// The more chip of the folded icons or the one chip of every icon: its text, whether it has the warn border, and the tabs of its list in the order of priority.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerMore {
    pub text: String,
    pub alert: bool,
    pub tabs: Vec<String>,
}

/// A room of the list of the idle chip: its name, or `None` for the layers without a room, and its tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct IdleRoom {
    pub room: Option<String>,
    pub tabs: Vec<String>,
}

/// The idle chip with the rooms of its list.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerIdle {
    pub text: String,
    pub rooms: Vec<IdleRoom>,
}

/// What the bar draws: the stage, the expanded icons in order, the chip of the folded icons and the idle chip.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerIcons {
    pub stage: Stage,
    pub icons: Vec<LayerIcon>,
    pub more: Option<LayerMore>,
    pub idle: Option<LayerIdle>,
}

/// Whether a layer has an icon of its own: an activity `attention`, `running` or `failed`, or shown.
fn expanded(layer: &StatusLayer) -> bool {
    matches!(
        layer.activity.as_deref(),
        Some("attention" | "running" | "failed")
    ) || layer.shown
}

/// The priority of an expanded layer: attention, then shown, then running, then failed.
fn rank(layer: &StatusLayer) -> u8 {
    match layer.activity.as_deref() {
        Some("attention") => 0,
        _ if layer.shown => 1,
        Some("running") => 2,
        _ => 3,
    }
}

/// Whether a layer keeps its icon in full through steps 1 and 2.
fn kept(layer: &StatusLayer) -> bool {
    layer.activity.as_deref() == Some("attention") || layer.shown
}

/// layer_icons gives the layer icons of the bar for `layers` in the order of `core.layers`. `icon` gives the width of a form of the
/// icon of a tab and `chip` the width of a chip; `gap` is the distance between two items and `width` the room of the bar.
pub fn layer_icons(
    layers: &[StatusLayer],
    icon: impl Fn(&str, Form) -> f32,
    chip: impl Fn(&str) -> f32,
    gap: f32,
    width: f32,
) -> LayerIcons {
    let mut shown: Vec<&StatusLayer> = layers.iter().filter(|layer| expanded(layer)).collect();
    // A stable sort keeps the order of core.layers among layers of one rank, except that the running layers stand latest first.
    shown.sort_by(|a, b| {
        rank(a).cmp(&rank(b)).then_with(|| {
            if rank(a) == 2 {
                b.since.cmp(&a.since)
            } else {
                std::cmp::Ordering::Equal
            }
        })
    });
    let idle = idle_chip(layers.iter().filter(|layer| !expanded(layer)).collect());
    let fits = |icons: &[LayerIcon], more: Option<&LayerMore>| {
        let mut sum = 0.;
        let mut items = icons.len();
        for item in icons {
            sum += icon(&item.tab, item.form);
        }
        for text in [
            more.map(|more| &more.text),
            idle.as_ref().map(|idle| &idle.text),
        ]
        .into_iter()
        .flatten()
        {
            sum += chip(text);
            items += 1;
        }
        sum + gap * items.saturating_sub(1) as f32 <= width
    };
    let answer = |stage, icons, more| LayerIcons {
        stage,
        icons,
        more,
        idle: idle.clone(),
    };

    let mut forms: Vec<LayerIcon> = shown
        .iter()
        .map(|layer| LayerIcon {
            tab: layer.tab.clone(),
            form: Form::Full,
        })
        .collect();
    if shown.is_empty() || fits(&forms, None) {
        return answer(Stage::Wide, forms, None);
    }
    // Step 1: the titles of the icons that are not kept end in an ellipsis, then from the lowest priority up they drop their titles.
    let open: Vec<usize> = (0..shown.len()).filter(|at| !kept(shown[*at])).collect();
    for at in &open {
        forms[*at].form = Form::Short;
    }
    if fits(&forms, None) {
        return answer(Stage::Short, forms, None);
    }
    for at in open.iter().rev() {
        forms[*at].form = Form::Icon;
        if fits(&forms, None) {
            return answer(Stage::Short, forms, None);
        }
    }
    // Step 2: from the lowest priority up the icons that are not kept fold into the more chip.
    let mut folded = Vec::new();
    for at in open.iter().rev() {
        folded.push(*at);
        let icons: Vec<LayerIcon> = (0..forms.len())
            .filter(|index| !folded.contains(index))
            .map(|index| forms[index].clone())
            .collect();
        let tabs: Vec<String> = (0..forms.len())
            .filter(|index| folded.contains(index))
            .map(|index| forms[index].tab.clone())
            .collect();
        let more = LayerMore {
            text: format!("진행 +{}", tabs.len()),
            alert: false,
            tabs,
        };
        if fits(&icons, Some(&more)) {
            return answer(Stage::Fold, icons, Some(more));
        }
    }
    // Step 3: every icon folds into one chip.
    let attention = shown
        .iter()
        .filter(|layer| layer.activity.as_deref() == Some("attention"))
        .count();
    let rest = format!("진행 +{}", shown.len() - attention);
    let text = if attention > 0 {
        format!("확인 {attention} · {rest}")
    } else {
        rest
    };
    let tabs = shown.iter().map(|layer| layer.tab.clone()).collect();
    answer(
        Stage::One,
        Vec::new(),
        Some(LayerMore {
            text,
            alert: attention > 0,
            tabs,
        }),
    )
}

/// The idle chip of the folded layers with their rooms in the order of first appearance, the layers without a room last.
fn idle_chip(folded: Vec<&StatusLayer>) -> Option<LayerIdle> {
    if folded.is_empty() {
        return None;
    }
    let mut rooms: Vec<IdleRoom> = Vec::new();
    let mut unnamed: Vec<String> = Vec::new();
    for layer in &folded {
        match &layer.room {
            None => unnamed.push(layer.tab.clone()),
            Some(name) => match rooms
                .iter_mut()
                .find(|room| room.room.as_ref() == Some(name))
            {
                Some(room) => room.tabs.push(layer.tab.clone()),
                None => rooms.push(IdleRoom {
                    room: Some(name.clone()),
                    tabs: vec![layer.tab.clone()],
                }),
            },
        }
    }
    if !unnamed.is_empty() {
        rooms.push(IdleRoom {
            room: None,
            tabs: unnamed,
        });
    }
    Some(LayerIdle {
        text: format!("대기 {}", folded.len()),
        rooms,
    })
}
