//! The layers of the status bar ([layers](../../../docs/spec/plugins.md#layers), Status bar): a layer that is shown or whose activity is
//! `attention`, `running` or `failed` keeps a button of its own, and the other layers, the idle layers, fold into the 대기 button of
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
    // default: layers without a home share the null room in refusals.
    room.unwrap_or("null")
}
