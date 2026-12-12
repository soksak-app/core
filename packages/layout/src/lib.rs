//! The one layout engine of spec surfaces ([spec surface layout](../../../docs/spec/spec-layout.md), F2183): the layout tree of a spec
//! surface, the size of its seat and the measures of its leaves give the rectangle of each node, by taffy at the version that gpui lays
//! out with. gpuikit links this crate; the page and mygo run the same crate built for wasm32 through [`soksak_layout_solve`], so the
//! four hosts place a spec surface by one implementation.
//!
//! Every field of a node is explicit and maps to one field of a taffy style; no taffy default is left to decide a place.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use taffy::prelude::*;
use taffy::style::Overflow;
use taffy::{LayoutInput, LayoutOutput};

/// Size is the size of a node on one axis: a fixed length, its content, or a share of a weight of the room that its holder leaves on
/// its main axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Px(f32),
    Content,
    Fill(f32),
}

impl<'de> Deserialize<'de> for Size {
    /// deserialize reads {"px": n}, "content" or {"fill": weight}; another form is refused.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Form {
            Word(String),
            Object { px: Option<f32>, fill: Option<f32> },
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
            } if fill > 0. => Ok(Self::Fill(fill)),
            Form::Object { .. } => Err(serde::de::Error::custom(
                "layout size names neither or both of px and a fill weight above 0",
            )),
        }
    }
}

/// Anchor places a node out of the flow of its holder, at offset from edge inside the padding of the holder.
#[derive(Clone, Debug, Deserialize)]
pub struct Anchor {
    pub edge: String,
    pub offset: f32,
}

/// Node is the layout of one node of a spec surface.
#[derive(Clone, Debug, Deserialize)]
pub struct Node {
    pub id: String,
    #[serde(default = "column")]
    pub axis: String,
    #[serde(default)]
    pub padding: [f32; 4],
    #[serde(default)]
    pub gap: f32,
    #[serde(default = "start")]
    pub cross: String,
    pub width: Size,
    pub height: Size,
    #[serde(default)]
    pub min: [f32; 2],
    #[serde(default)]
    pub scroll: Option<String>,
    #[serde(default)]
    pub anchor: Option<Anchor>,
    #[serde(default)]
    pub leaf: bool,
    #[serde(default)]
    pub children: Vec<Node>,
}

fn column() -> String {
    "column".into()
}

fn start() -> String {
    "start".into()
}

/// Rect is the solved rectangle of a node relative to the seat; content is the content height of a holder of scroll y.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub content: f32,
}

/// Input is one call of the engine: the layout tree, the size of its seat and the content size [w, h] of each leaf by its id.
#[derive(Clone, Debug, Deserialize)]
pub struct Input {
    pub tree: Node,
    pub seat: Seat,
    #[serde(default)]
    pub measure: BTreeMap<String, [f32; 2]>,
}

/// Seat is the size of the seat of a spec surface.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Seat {
    pub w: f32,
    pub h: f32,
}

/// The taffy style of node in a holder of axis holder (None for the root), every field set.
fn style_of(node: &Node, holder: Option<&Node>) -> Result<Style, String> {
    let row = node.axis == "row";
    if !row && node.axis != "column" {
        return Err(format!(
            "{}: axis {} is not row or column",
            node.id, node.axis
        ));
    }
    let along_row = holder.is_some_and(|holder| holder.axis == "row");
    // A fill on the main axis of the holder grows from basis 0 by its weight; a fill across it stretches (align-self stretch).
    let main_size = if along_row { node.width } else { node.height };
    let (grow, basis) = match (holder, main_size) {
        (Some(_), Size::Fill(weight)) => (weight, Dimension::length(0.)),
        _ => (0., Dimension::auto()),
    };
    let length = |size: Size, main: bool| match size {
        Size::Px(px) => Dimension::length(px),
        // The root fills its seat; a fill on the main axis is its basis and grow; a fill across is the stretch of align-self.
        Size::Fill(_) if holder.is_none() => Dimension::percent(1.),
        Size::Fill(_) if !main => Dimension::auto(),
        _ => Dimension::auto(),
    };
    let cross_fill = match (holder, if along_row { node.height } else { node.width }) {
        (Some(_), Size::Fill(_)) => Some(AlignSelf::STRETCH),
        _ => None,
    };
    let align = |cross: &str| -> Result<AlignItems, String> {
        Ok(match cross {
            "start" => AlignItems::FLEX_START,
            "center" => AlignItems::CENTER,
            "end" => AlignItems::FLEX_END,
            "stretch" => AlignItems::STRETCH,
            other => {
                return Err(format!(
                    "{}: cross {other} is not start, center, end or stretch",
                    node.id
                ));
            }
        })
    };
    let anchored = node.anchor.as_ref();
    let inset = |edge: &str| match anchored {
        Some(anchor) if anchor.edge == edge => LengthPercentageAuto::length(anchor.offset),
        _ => LengthPercentageAuto::auto(),
    };
    if let Some(anchor) = anchored
        && !["top", "bottom", "left", "right"].contains(&anchor.edge.as_str())
    {
        return Err(format!(
            "{}: anchor edge {} is not top, bottom, left or right",
            node.id, anchor.edge
        ));
    }
    let scrolls = match node.scroll.as_deref() {
        None | Some("none") => false,
        Some("y") => true,
        Some(other) => return Err(format!("{}: scroll {other} is not none or y", node.id)),
    };
    let [top, right, bottom, left] = node.padding;
    Ok(Style {
        display: Display::Flex,
        box_sizing: BoxSizing::BorderBox,
        position: if anchored.is_some() {
            Position::Absolute
        } else {
            Position::Relative
        },
        inset: taffy::Rect {
            left: inset("left"),
            right: inset("right"),
            top: inset("top"),
            bottom: inset("bottom"),
        },
        overflow: taffy::Point {
            x: Overflow::Visible,
            y: if scrolls {
                Overflow::Scroll
            } else {
                Overflow::Visible
            },
        },
        scrollbar_width: 0.,
        flex_direction: if row {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        },
        flex_wrap: FlexWrap::NoWrap,
        flex_grow: grow,
        // A node shrinks only as its weight of fill shares: a fixed or a content node keeps its size.
        flex_shrink: 0.,
        flex_basis: basis,
        size: taffy::Size {
            width: length(node.width, along_row),
            height: length(node.height, !along_row),
        },
        min_size: taffy::Size {
            width: LengthPercentageAuto::length(node.min[0]),
            height: LengthPercentageAuto::length(node.min[1]),
        },
        max_size: taffy::Size {
            width: LengthPercentageAuto::auto(),
            height: LengthPercentageAuto::auto(),
        },
        padding: taffy::Rect {
            left: LengthPercentage::length(left),
            right: LengthPercentage::length(right),
            top: LengthPercentage::length(top),
            bottom: LengthPercentage::length(bottom),
        },
        margin: taffy::Rect::zero(),
        border: taffy::Rect::zero(),
        gap: taffy::Size {
            width: LengthPercentage::length(node.gap),
            height: LengthPercentage::length(node.gap),
        },
        align_items: align(&node.cross)?,
        align_self: cross_fill,
        justify_content: JustifyContent::FLEX_START,
        align_content: AlignContent::FLEX_START,
        ..Style::default()
    })
}

/// The leaf measures of the tree, by the taffy node of each leaf.
struct Leaf {
    size: [f32; 2],
}

fn build(
    taffy: &mut TaffyTree<Leaf>,
    node: &Node,
    holder: Option<&Node>,
    measures: &BTreeMap<String, [f32; 2]>,
    ids: &mut Vec<(NodeId, String)>,
) -> Result<NodeId, String> {
    let style = style_of(node, holder)?;
    let id = if node.children.is_empty() {
        let size = if node.leaf {
            *measures
                .get(&node.id)
                .ok_or_else(|| format!("{}: a leaf has no measure", node.id))?
        } else {
            [0., 0.]
        };
        taffy
            .new_leaf_with_context(style, Leaf { size })
            .map_err(|error| error.to_string())?
    } else {
        let mut children = Vec::with_capacity(node.children.len());
        for child in &node.children {
            children.push(build(taffy, child, Some(node), measures, ids)?);
        }
        taffy
            .new_with_children(style, &children)
            .map_err(|error| error.to_string())?
    };
    ids.push((id, node.id.clone()));
    Ok(id)
}

/// solve returns the rectangle of each node of the input by its id, relative to the seat, or the refusal of a node that is no layout.
pub fn solve(input: &Input) -> Result<BTreeMap<String, Rect>, String> {
    let mut taffy: TaffyTree<Leaf> = TaffyTree::new();
    // The engine rounds nothing; a host rounds to its device pixels only when it paints (docs/spec/spec-layout.md#the-solver).
    taffy.disable_rounding();
    let mut ids = Vec::new();
    let root = build(&mut taffy, &input.tree, None, &input.measure, &mut ids)?;
    let seat = taffy::Size {
        width: AvailableSpace::Definite(input.seat.w),
        height: AvailableSpace::Definite(input.seat.h),
    };
    taffy
        .compute_layout_with_measure(root, seat, |input: LayoutInput, _node, leaf, _style| {
            // A leaf takes its measured content, or the size that its holder gives it on an axis.
            let size = leaf.map_or([0., 0.], |leaf| leaf.size);
            LayoutOutput::from_outer_size(taffy::Size {
                // default: an axis that its holder does not size takes the measured content of the leaf.
                width: input.known_dimensions.width.unwrap_or(size[0]),
                // default: an axis that its holder does not size takes the measured content of the leaf.
                height: input.known_dimensions.height.unwrap_or(size[1]),
            })
        })
        .map_err(|error| error.to_string())?;
    let mut rects = BTreeMap::new();
    place(&taffy, root, 0., 0., &mut rects, &ids)?;
    Ok(rects)
}

fn place(
    taffy: &TaffyTree<Leaf>,
    node: NodeId,
    x: f32,
    y: f32,
    rects: &mut BTreeMap<String, Rect>,
    ids: &[(NodeId, String)],
) -> Result<(), String> {
    let layout = taffy.layout(node).map_err(|error| error.to_string())?;
    let (at_x, at_y) = (x + layout.location.x, y + layout.location.y);
    let name = ids
        .iter()
        .find(|(id, _)| *id == node)
        .map(|(_, name)| name.clone())
        .unwrap_or_default(); // default: every built node has its id
    let scrolls = taffy
        .style(node)
        .map(|style| style.overflow.y == Overflow::Scroll)
        .unwrap_or(false); // default: a built node has its style
    rects.insert(
        name,
        Rect {
            x: at_x,
            y: at_y,
            w: layout.size.width,
            h: layout.size.height,
            content: if scrolls {
                layout.scrollable_overflow_rect.bottom
            } else {
                0.
            },
        },
    );
    for child in taffy.children(node).map_err(|error| error.to_string())? {
        place(taffy, child, at_x, at_y, rects, ids)?;
    }
    Ok(())
}

/// solve_json reads an input of JSON and writes its rects as JSON {"rects": {id: rect}}, or {"error": text} for a refused input.
pub fn solve_json(input: &[u8]) -> Vec<u8> {
    let answer = match serde_json::from_slice::<Input>(input)
        .map_err(|error| error.to_string())
        .and_then(|input| solve(&input))
    {
        Ok(rects) => serde_json::json!({ "rects": rects }),
        Err(error) => serde_json::json!({ "error": error }),
    };
    serde_json::to_vec(&answer).unwrap_or_default() // default: a value of json! always writes
}

// The plain wasm ABI: the host allocates the input in the memory of the module, calls soksak_layout_solve with its place and length,
// and reads the answer at the place and the length that it returns, packed as (place << 32) | length; then it frees both. No
// wasm-bindgen: the page and mygo (wazero) call the module the same way. A place is an address of the 32-bit memory of wasm32, so the
// ABI exists only there.

/// soksak_layout_alloc returns the place of length bytes of the memory of the module for the host to write.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn soksak_layout_alloc(length: u32) -> u32 {
    let mut bytes = Vec::<u8>::with_capacity(length as usize);
    let place = bytes.as_mut_ptr() as u32;
    std::mem::forget(bytes);
    place
}

/// soksak_layout_free frees length bytes at place that soksak_layout_alloc or soksak_layout_solve gave.
///
/// # Safety
/// place and length must be those of one allocation of this module that was not freed.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn soksak_layout_free(place: u32, length: u32) {
    // SAFETY: the caller gives back one allocation of this module of that capacity.
    drop(unsafe { Vec::from_raw_parts(place as *mut u8, 0, length as usize) });
}

/// soksak_layout_solve reads the input of length bytes at place, which it frees, and returns the answer of solve_json packed as
/// (place << 32) | length, whose bytes the host frees with soksak_layout_free.
///
/// # Safety
/// place and length must be an allocation of soksak_layout_alloc that the host wrote whole.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn soksak_layout_solve(place: u32, length: u32) -> u64 {
    // SAFETY: the caller gives one allocation of soksak_layout_alloc of length bytes, written whole.
    let input = unsafe { Vec::from_raw_parts(place as *mut u8, length as usize, length as usize) };
    let mut answer = solve_json(&input);
    drop(input);
    answer.shrink_to_fit();
    let (at, size) = (answer.as_mut_ptr() as u64, answer.len() as u64);
    std::mem::forget(answer);
    (at << 32) | size
}
