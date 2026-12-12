//! The solver of the places of the nodes of a spec surface ([spec surface layout](../../../docs/spec/spec-layout.md), F2183): a pure
//! function of the layout tree, the size of the seat and the measures of its leaves, which gives the rectangle of each node relative to
//! the seat. The page (packages/workbench/spec-layout.js) and mygo (spec_layout.go) run the same steps; the shared cases are
//! docs/spec/cases/spec-layout-solver.json.

use std::collections::BTreeMap;

use serde::Deserialize;

/// SpecLayoutSize is the size of a node on one axis: a fixed length, its content, or a share of a weight of the room that its holder
/// leaves on its main axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpecLayoutSize {
    Px(f64),
    Content,
    Fill(f64),
}

impl<'de> Deserialize<'de> for SpecLayoutSize {
    /// deserialize reads {"px": n}, "content" or {"fill": weight}; another form is refused.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Form {
            Word(String),
            Object { px: Option<f64>, fill: Option<f64> },
        }
        match Form::deserialize(deserializer)? {
            Form::Word(word) if word == "content" => Ok(Self::Content),
            Form::Word(word) => Err(serde::de::Error::custom(format!(
                "layout size {word:?} is not content"
            ))),
            Form::Object {
                px: Some(px),
                fill: None,
            } => Ok(Self::Px(px)),
            Form::Object {
                px: None,
                fill: Some(fill),
            } => Ok(Self::Fill(fill)),
            Form::Object { .. } => Err(serde::de::Error::custom(
                "layout size names neither or both of px and fill",
            )),
        }
    }
}

/// SpecLayoutAnchor places a node out of the flow of its holder, at offset from edge inside the padding of the holder.
#[derive(Clone, Debug, Deserialize)]
pub struct SpecLayoutAnchor {
    pub edge: String,
    pub offset: f64,
}

/// SpecLayoutNode is the layout of one node: every field is written by the generator, none is left to a host.
#[derive(Clone, Debug, Deserialize)]
pub struct SpecLayoutNode {
    pub id: String,
    #[serde(default)]
    pub axis: String,
    #[serde(default)]
    pub padding: [f64; 4],
    #[serde(default)]
    pub gap: f64,
    #[serde(default)]
    pub cross: String,
    pub width: SpecLayoutSize,
    pub height: SpecLayoutSize,
    #[serde(default)]
    pub min: [f64; 2],
    #[serde(default)]
    pub scroll: String,
    #[serde(default)]
    pub anchor: Option<SpecLayoutAnchor>,
    #[serde(default)]
    pub leaf: bool,
    #[serde(default)]
    pub children: Vec<SpecLayoutNode>,
}

/// SpecLayoutRect is the solved rectangle of a node relative to the seat; content is the content height of a holder of scroll y.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpecLayoutRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub content: f64,
}

impl SpecLayoutNode {
    /// side is the size of the node on the width axis (or the height axis) and its least size on it.
    fn side(&self, width: bool) -> (SpecLayoutSize, f64) {
        if width {
            (self.width, self.min[0])
        } else {
            (self.height, self.min[1])
        }
    }
}

/// solve_spec_layout returns the rectangle of each node of tree in a seat of w by h by the steps of
/// [the solver](../../../docs/spec/spec-layout.md#the-solver), by the id of each node. measure gives the content size of a leaf laid out
/// at most a width wide.
pub fn solve_spec_layout(
    tree: &SpecLayoutNode,
    w: f64,
    h: f64,
    measure: &dyn Fn(&SpecLayoutNode, f64) -> (f64, f64),
) -> BTreeMap<String, SpecLayoutRect> {
    let mut rects = BTreeMap::new();
    place(
        tree,
        SpecLayoutRect {
            x: 0.,
            y: 0.,
            w,
            h,
            content: 0.,
        },
        measure,
        &mut rects,
    );
    rects
}

type Measure<'a> = &'a dyn Fn(&SpecLayoutNode, f64) -> (f64, f64);

/// content is the content size of n at most width wide (step 4).
fn content(n: &SpecLayoutNode, width: f64, measure: Measure) -> (f64, f64) {
    let (pad_x, pad_y) = (n.padding[1] + n.padding[3], n.padding[0] + n.padding[2]);
    if n.children.is_empty() {
        if !n.leaf {
            return (pad_x, pad_y);
        }
        let (w, h) = measure(n, (width - pad_x).max(0.));
        return (w + pad_x, h + pad_y);
    }
    let inner = (width - pad_x).max(0.);
    let (mut along, mut across, mut count) = (0., 0f64, 0usize);
    for child in n.children.iter().filter(|child| child.anchor.is_none()) {
        count += 1;
        let (w, h) = size_on(child, inner, measure);
        if n.axis == "row" {
            along += w;
            across = across.max(h);
        } else {
            along += h;
            across = across.max(w);
        }
    }
    along += n.gap * count.saturating_sub(1) as f64;
    if n.axis == "row" {
        (along + pad_x, across + pad_y)
    } else {
        (across + pad_x, along + pad_y)
    }
}

/// size_on is the size that child takes of itself in a room of width room: its px, else its content.
fn size_on(child: &SpecLayoutNode, room: f64, measure: Measure) -> (f64, f64) {
    let width = match child.width {
        SpecLayoutSize::Px(px) => px,
        _ => room,
    };
    let (mut w, mut h) = content(child, width, measure);
    if let SpecLayoutSize::Px(px) = child.width {
        w = px;
    }
    if let SpecLayoutSize::Px(px) = child.height {
        h = px;
    }
    (child.min[0].max(w), child.min[1].max(h))
}

fn place(
    n: &SpecLayoutNode,
    rect: SpecLayoutRect,
    measure: Measure,
    rects: &mut BTreeMap<String, SpecLayoutRect>,
) {
    rects.insert(n.id.clone(), rect);
    if n.children.is_empty() {
        return;
    }
    let row = n.axis == "row";
    let [top, right, bottom, left] = n.padding;
    // Step 1: the room of the holder.
    let (rx, ry) = (rect.x + left, rect.y + top);
    let (rw, rh) = (
        (rect.w - left - right).max(0.),
        (rect.h - top - bottom).max(0.),
    );
    let (main, cross_room) = if row { (rw, rh) } else { (rh, rw) };
    let scrolls = n.scroll == "y";
    // Step 2: the flow children.
    let flow: Vec<&SpecLayoutNode> = n
        .children
        .iter()
        .filter(|child| child.anchor.is_none())
        .collect();
    // Step 3: the cross size of each flow child.
    let crosses: Vec<f64> = flow
        .iter()
        .map(|child| {
            let (size, least) = child.side(!row);
            match size {
                SpecLayoutSize::Px(px) => cross_room.min(least.max(px)),
                SpecLayoutSize::Fill(_) => cross_room,
                _ if n.cross == "stretch" => cross_room,
                _ => {
                    let width = match (row, child.width) {
                        (true, SpecLayoutSize::Px(px)) => px,
                        (true, _) => main,
                        (false, _) => cross_room,
                    };
                    let (w, h) = content(child, width, measure);
                    cross_room.min(least.max(if row { h } else { w }))
                }
            }
        })
        .collect();
    // Step 5: the main size of each fixed and content child; a fill of a scroll takes its content.
    let mut mains: Vec<Option<f64>> = flow
        .iter()
        .zip(&crosses)
        .map(|(child, cross)| {
            let (size, least) = child.side(row);
            match size {
                SpecLayoutSize::Px(px) => Some(least.max(px)),
                SpecLayoutSize::Fill(_) if !scrolls => None,
                _ => {
                    let (w, h) = content(child, if row { main } else { *cross }, measure);
                    Some(least.max(if row { w } else { h }))
                }
            }
        })
        .collect();
    let used = mains.iter().flatten().sum::<f64>() + n.gap * flow.len().saturating_sub(1) as f64;
    // Step 6: the fill children share the free room by weight from 0.
    let free = if scrolls { 0. } else { (main - used).max(0.) };
    let weight_of = |child: &SpecLayoutNode| match child.side(row).0 {
        SpecLayoutSize::Fill(weight) => weight,
        _ => 0.,
    };
    let weights: f64 = flow
        .iter()
        .zip(&mains)
        .filter(|(_, each)| each.is_none())
        .map(|(child, _)| weight_of(child))
        .sum();
    for (child, each) in flow.iter().zip(mains.iter_mut()) {
        if each.is_none() {
            let share = if weights > 0. {
                free * weight_of(child) / weights
            } else {
                0.
            };
            *each = Some(child.side(row).1.max(share));
        }
    }
    // Steps 7 and 8: along the main axis from the start of the room, across by the cross alignment of the holder.
    let (mut at, mut extent) = (0., 0.);
    for ((child, cross), each) in flow.iter().zip(&crosses).zip(&mains) {
        let length = each.unwrap_or_default(); // default: step 6 gave every fill child its share
        let fills = matches!(child.side(!row).0, SpecLayoutSize::Fill(_)) || n.cross == "stretch";
        let offset = match n.cross.as_str() {
            _ if fills => 0.,
            "center" => (cross_room - cross) / 2.,
            "end" => cross_room - cross,
            _ => 0.,
        };
        let placed = if row {
            SpecLayoutRect {
                x: rx + at,
                y: ry + offset,
                w: length,
                h: *cross,
                content: 0.,
            }
        } else {
            SpecLayoutRect {
                x: rx + offset,
                y: ry + at,
                w: *cross,
                h: length,
                content: 0.,
            }
        };
        place(child, placed, measure, rects);
        at += length + n.gap;
        extent = at - n.gap;
    }
    // Step 9: the children of an anchor stand at their offset from their edge inside the padding of the holder.
    let aligned = |start: f64, length: f64, size: f64| match n.cross.as_str() {
        "center" => start + (length - size) / 2.,
        "end" => start + length - size,
        _ => start,
    };
    for child in &n.children {
        let Some(anchor) = &child.anchor else {
            continue;
        };
        let (mut w, mut h) = size_on(child, rw, measure);
        if matches!(child.width, SpecLayoutSize::Fill(_)) {
            w = rw;
        }
        if matches!(child.height, SpecLayoutSize::Fill(_)) {
            h = rh;
        }
        let (mut x, mut y) = (aligned(rx, rw, w), aligned(ry, rh, h));
        match anchor.edge.as_str() {
            "left" => x = rx + anchor.offset,
            "right" => x = rx + rw - anchor.offset - w,
            "top" => y = ry + anchor.offset,
            "bottom" => y = ry + rh - anchor.offset - h,
            _ => {}
        }
        place(
            child,
            SpecLayoutRect {
                x,
                y,
                w,
                h,
                content: 0.,
            },
            measure,
            rects,
        );
    }
    // Step 10: a scroll keeps its rectangle and records its content height.
    if scrolls && let Some(placed) = rects.get_mut(&n.id) {
        placed.content = extent + top + bottom;
    }
}
