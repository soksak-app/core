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
    /// The border width on the left and the top side, part of the padding, which the answer gives as the inset of the node.
    #[serde(default)]
    pub inset: [f32; 2],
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
    /// A holder of wrap lays its items out in lines that wrap at its width, each line at the gap of the holder.
    #[serde(default)]
    pub wrap: bool,
    /// A leaf of fixed has its measured height at every width.
    #[serde(default)]
    pub fixed: bool,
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
    /// The border width on the left and the top side of a node of a drawn tree, inside which a host places the boxes of its children:
    /// a host box is placed relative to the box of its holder inside the border of the holder (docs/spec/spec-layout.md#placement).
    #[serde(skip_serializing_if = "is_zero")]
    pub inset: [f32; 2],
}

fn is_zero(inset: &[f32; 2]) -> bool {
    *inset == [0., 0.]
}

/// Input is one call of the engine: the layout tree, the size of its seat and the content size [w, h] of each leaf by its id.
#[derive(Clone, Debug, Deserialize)]
pub struct Input {
    pub tree: Node,
    pub seat: Seat,
    #[serde(default)]
    pub measure: BTreeMap<String, [f32; 2]>,
}

/// Seat is the size of the seat of a spec surface; a seat of no height, such as a region of a scrolling page, takes the height of its
/// content, which the rect of the root gives.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Seat {
    pub w: f32,
    pub h: Option<f32>,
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
        flex_wrap: if node.wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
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
    ids: &mut Vec<(NodeId, String, [f32; 2])>,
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
    ids.push((id, node.id.clone(), node.inset));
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
        height: input
            .seat
            .h
            .map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
    };
    taffy
        .compute_layout_with_measure(root, seat, |input: LayoutInput, _node, leaf, _style| {
            // A leaf takes its measured content, or the size that its holder gives it on an axis; its content width fits the room
            // that its holder has for it (fit-content), so a host measures its height again at that width.
            let size = leaf.map_or([0., 0.], |leaf| leaf.size);
            let room = match input.available_space.width {
                AvailableSpace::Definite(room) => room.max(0.),
                // default: a holder of no definite room bounds no width of its leaf.
                _ => f32::INFINITY,
            };
            LayoutOutput::from_outer_size(taffy::Size {
                // default: an axis that the holder does not fix takes the measured width of the leaf, at most the room of its holder.
                width: input.known_dimensions.width.unwrap_or(size[0].min(room)),
                // default: an axis that the holder does not fix takes the measured height of the leaf.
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
    ids: &[(NodeId, String, [f32; 2])],
) -> Result<(), String> {
    let layout = taffy.layout(node).map_err(|error| error.to_string())?;
    let (at_x, at_y) = (x + layout.location.x, y + layout.location.y);
    let (name, inset) = ids
        .iter()
        .find(|(id, _, _)| *id == node)
        .map(|(_, name, inset)| (name.clone(), *inset))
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
            inset,
        },
    );
    for child in taffy.children(node).map_err(|error| error.to_string())? {
        place(taffy, child, at_x, at_y, rects, ids)?;
    }
    Ok(())
}

/// The kinds table of the generator (packages/layout/kinds.json): the layout of the look of each spec-drawn kind and of its modifiers.
const KINDS: &str = include_str!("../kinds.json");

/// Extent is a width or a height of a look: "fill", a token, or the prop of the drawn node that holds its length in points.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Extent {
    Token(String),
    Prop { prop: String },
}

#[derive(Clone, Debug, Default, Deserialize)]
struct KindLook {
    axis: Option<String>,
    gap: Option<String>,
    padding: Option<[String; 4]>,
    border: Option<[bool; 4]>,
    cross: Option<String>,
    grow: Option<bool>,
    width: Option<Extent>,
    height: Option<Extent>,
    scroll: Option<String>,
    #[serde(rename = "minHeight")]
    min_height: Option<String>,
    #[serde(rename = "minWidth")]
    min_width: Option<String>,
    wrap: Option<bool>,
    square: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
struct KindModifier {
    prop: String,
    value: Option<String>,
    look: KindLook,
}

#[derive(Clone, Debug, Deserialize)]
struct Kind {
    holder: bool,
    look: KindLook,
    modifiers: Vec<KindModifier>,
    /// The kind of the row that holds each child of a list.
    rows: Option<String>,
    /// The kind of the scroll of a windowed list and of the spaces of the rows before and after its drawn rows.
    scroll: Option<String>,
    space: Option<String>,
    /// A leaf of a fixed height has its measured height at every width, as the space of a windowed list that stands for its rows.
    #[serde(default)]
    fixed: bool,
}

#[derive(Deserialize)]
struct KindsFile {
    kinds: BTreeMap<String, Kind>,
}

/// Drawn is a node of the drawn tree of a host (docs/spec/spec-renderer.md#shadow-tree): its kind, its path, its resolved props and its
/// children; the fields that do not place a node are left out.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Drawn {
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub props: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub children: Vec<Drawn>,
    /// A windowed list (docs/spec/spec-renderer.md#windowed-lists) scrolls in the scroll of its kind, between the spaces at
    /// <path>/before and <path>/after, whose heights the host gives as their measures.
    #[serde(default)]
    pub windowed: bool,
}

/// The drawn tree with the parts that every host draws around the children of a list: each child in a row of the kind at
/// <list path>/row/<index>, and a windowed list in its scroll at <list path>/scroll between its spaces.
fn with_parts(drawn: &Drawn, kinds: &BTreeMap<String, Kind>) -> Drawn {
    let kind = kinds.get(&drawn.kind);
    let mut children: Vec<Drawn> = drawn
        .children
        .iter()
        .map(|child| with_parts(child, kinds))
        .collect();
    if let Some(rows) = kind.and_then(|kind| kind.rows.as_ref()) {
        children = children
            .into_iter()
            .enumerate()
            .map(|(index, child)| part(rows, format!("{}/row/{index}", drawn.path), vec![child]))
            .collect();
    }
    let list = Drawn {
        children,
        windowed: false,
        ..drawn.clone()
    };
    match kind.map(|kind| (&kind.scroll, &kind.space)) {
        Some((Some(scroll), Some(space))) if drawn.windowed => part(
            scroll,
            format!("{}/scroll", drawn.path),
            vec![
                part(space, format!("{}/before", drawn.path), Vec::new()),
                list,
                part(space, format!("{}/after", drawn.path), Vec::new()),
            ],
        ),
        _ => list,
    }
}

fn part(kind: &str, path: String, children: Vec<Drawn>) -> Drawn {
    Drawn {
        kind: kind.into(),
        path,
        props: serde_json::Map::new(),
        children,
        windowed: false,
    }
}

/// DrawnInput is one call of the engine on a drawn tree: the drawn roots, the seat, the length in points of each token that the kinds
/// name (u-k, chrome metrics, bw), and the box size [w, h] of each leaf by its path, as its generated component draws it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnInput {
    pub drawn: Vec<Drawn>,
    pub seat: Seat,
    pub lengths: BTreeMap<String, f32>,
    #[serde(default)]
    pub measure: BTreeMap<String, [f32; 2]>,
    /// The height of a leaf at a width that the engine asked for, [width, height] by its path.
    #[serde(default)]
    pub heights: BTreeMap<String, [f32; 2]>,
}

/// DrawnAnswer is the answer of the engine on a drawn tree: the rect of each node by its path, and the width of each leaf whose height
/// at that width the engine needs. A host measures each leaf that the answer asks for at its width, gives the heights with the same input
/// and calls again; an answer that asks for nothing is the placement. The second answer asks for nothing: the widths follow from the
/// natural measures alone, which do not change between the two calls.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DrawnAnswer {
    pub rects: BTreeMap<String, Rect>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub ask: BTreeMap<String, f32>,
}

/// The value of the prop of a drawn node as the generated drawers read a choice or a flag: a string, a number or a boolean as text.
fn prop_text(drawn: &Drawn, prop: &str) -> Option<String> {
    match drawn.props.get(prop)? {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Bool(flag) => Some(flag.to_string()),
        serde_json::Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// The look of a drawn node: the look of its kind with the look of each modifier whose prop holds, in their order.
fn look_of(kind: &Kind, drawn: &Drawn) -> KindLook {
    let mut look = kind.look.clone();
    for modifier in &kind.modifiers {
        let holds = match (&modifier.value, prop_text(drawn, &modifier.prop)) {
            (Some(value), Some(text)) => *value == text,
            (None, Some(text)) => text == "true",
            _ => false,
        };
        if !holds {
            continue;
        }
        let over = &modifier.look;
        macro_rules! take {
            ($($field:ident),*) => { $(if over.$field.is_some() { look.$field = over.$field.clone(); })* };
        }
        take!(
            axis, gap, padding, border, cross, grow, width, height, scroll, min_height, min_width,
            wrap, square
        );
    }
    look
}

/// A drawn tree as the layout nodes of the engine, its kinds read from the table and its tokens resolved to lengths.
fn node_of(
    drawn: &Drawn,
    kinds: &BTreeMap<String, Kind>,
    lengths: &BTreeMap<String, f32>,
    holder_axis: Option<&str>,
) -> Result<Node, String> {
    let kind = kinds
        .get(&drawn.kind)
        .ok_or_else(|| format!("{}: kind {} has no layout", drawn.path, drawn.kind))?;
    let look = look_of(kind, drawn);
    let length = |token: &str| -> Result<f32, String> {
        if token == "u-0" {
            return Ok(0.);
        }
        lengths
            .get(token)
            .copied()
            .ok_or_else(|| format!("{}: the length {token} is not given", drawn.path))
    };
    let border = lengths.get("bw").copied().unwrap_or_default(); // default: a host of no border width gives 0
    let mut padding = [0f32; 4];
    if let Some(sides) = &look.padding {
        for (at, side) in sides.iter().enumerate() {
            padding[at] = length(side)?;
        }
    }
    let mut inset = [0f32; 2];
    if let Some(sides) = look.border {
        for (at, drawn) in sides.iter().enumerate() {
            if *drawn {
                padding[at] += border;
            }
        }
        // The border is on the top side (0) and the left side (3) of the order top, right, bottom, left.
        inset = [
            if sides[3] { border } else { 0. },
            if sides[0] { border } else { 0. },
        ];
    }
    let axis = look.axis.clone().unwrap_or_else(|| "row".into()); // default: a look of no direction is a row, as the page writes it
    let along_row = holder_axis == Some("row");
    let extent = |declared: &Option<Extent>, main: bool| -> Result<Size, String> {
        match declared {
            Some(Extent::Token(token)) if token == "fill" => return Ok(Size::Fill(1.)),
            // A size of a token is that fixed length.
            Some(Extent::Token(token)) => return Ok(Size::Px(length(token)?)),
            // A size of a prop is the length that the node gives; a node that gives none takes its content.
            Some(Extent::Prop { prop }) => {
                if let Some(given) = drawn.props.get(prop).and_then(serde_json::Value::as_f64) {
                    return Ok(Size::Px(given as f32));
                }
            }
            None => {}
        }
        if main && look.grow == Some(true) {
            return Ok(Size::Fill(1.));
        }
        Ok(Size::Content)
    };
    // A node of a fill on an axis takes the room of its holder there; a node of none takes its content, a leaf its measured box.
    let mut width = extent(&look.width, along_row)?;
    let height = extent(&look.height, !along_row && holder_axis.is_some())?;
    // A square box is as wide as its fixed height.
    if look.square == Some(true)
        && let Size::Px(side) = height
    {
        width = Size::Px(side);
    }
    let min = [
        look.min_width
            .as_deref()
            .map(length)
            .transpose()?
            .unwrap_or_default(), // default: a look of no min width has 0
        look.min_height
            .as_deref()
            .map(length)
            .transpose()?
            .unwrap_or_default(), // default: a look of no min height has 0
    ];
    let children = if kind.holder {
        drawn
            .children
            .iter()
            .map(|child| node_of(child, kinds, lengths, Some(&axis)))
            .collect::<Result<_, _>>()?
    } else {
        Vec::new()
    };
    Ok(Node {
        id: drawn.path.clone(),
        axis: axis.clone(),
        padding,
        inset,
        gap: look
            .gap
            .as_deref()
            .map(length)
            .transpose()?
            .unwrap_or_default(), // default: a look of no gap has 0
        cross: look.cross.clone().unwrap_or_else(|| "stretch".into()), // default: a look of no align stretches, the page default
        width,
        height,
        min,
        scroll: look.scroll.clone(),
        anchor: None,
        leaf: !kind.holder,
        wrap: look.wrap == Some(true),
        fixed: kind.fixed,
        children,
    })
}

/// on_grid is length up to the next 1/64 of a point, the LayoutUnit of Chrome; a length on the grid stays.
pub fn on_grid(length: f32) -> f32 {
    (length * 64.).ceil() / 64.
}

/// solve_drawn places the drawn tree of a host: the drawn roots stand in the generated root of a spec surface (cardSpecSurface), a
/// column that fills the seat. This is the one measuring procedure of every host (docs/spec/spec-layout.md#leaves): the natural box of
/// each leaf gives each width; a leaf that stands at another width than its natural one needs its height there, which the engine takes
/// from heights or asks for; the heights then give the placement.
pub fn solve_drawn(input: &DrawnInput) -> Result<DrawnAnswer, String> {
    let kinds = serde_json::from_str::<KindsFile>(KINDS)
        .map_err(|error| format!("kinds.json: {error}"))?
        .kinds;
    let root = Drawn {
        kind: "cardSpecSurface".into(),
        path: String::new(),
        props: serde_json::Map::new(),
        children: input.drawn.clone(),
        windowed: false,
    };
    let tree = node_of(&with_parts(&root, &kinds), &kinds, &input.lengths, None)?;
    let mut leaves = Vec::new();
    leaves_of(&tree, &mut leaves);
    // Step 0: each measured size of a leaf stands on the grid of the LayoutUnit of Chrome, the next 1/64 of a point up, on every host.
    let mut measure = BTreeMap::new();
    for leaf in &leaves {
        let size = input
            .measure
            .get(&leaf.id)
            .ok_or_else(|| format!("{}: the leaf has no measure", leaf.id))?;
        measure.insert(leaf.id.clone(), size.map(on_grid));
    }
    let mut call = Input {
        tree: tree.clone(),
        seat: input.seat,
        measure,
    };
    let rects = solve(&call)?;
    let mut ask = BTreeMap::new();
    let mut changed = false;
    for leaf in &leaves {
        // A leaf of a fixed height, as a space of a windowed list that stands for its rows, has that height at every width.
        if matches!(leaf.height, Size::Px(_)) || leaf.fixed {
            continue;
        }
        let width = rects[&leaf.id].w;
        let natural = call.measure[&leaf.id];
        if width == natural[0] {
            continue;
        }
        match input.heights.get(&leaf.id) {
            Some([at, height]) if *at == width => {
                let height = on_grid(*height);
                if height != natural[1] {
                    call.measure.insert(leaf.id.clone(), [natural[0], height]);
                    changed = true;
                }
            }
            _ => {
                ask.insert(leaf.id.clone(), width);
            }
        }
    }
    let rects = if changed { solve(&call)? } else { rects };
    Ok(DrawnAnswer { rects, ask })
}

/// The leaves of a tree, in their order.
fn leaves_of<'a>(node: &'a Node, leaves: &mut Vec<&'a Node>) {
    if node.leaf {
        leaves.push(node);
    }
    for child in &node.children {
        leaves_of(child, leaves);
    }
}

/// solve_drawn_json reads a drawn input of JSON and writes its answer as JSON {"rects": {path: rect}, "ask": {path: width}}, or
/// {"error": text} for a refused input.
pub fn solve_drawn_json(input: &[u8]) -> Vec<u8> {
    let answer = match serde_json::from_slice::<DrawnInput>(input)
        .map_err(|error| error.to_string())
        .and_then(|input| solve_drawn(&input))
    {
        Ok(answer) => serde_json::to_vec(&answer),
        Err(error) => serde_json::to_vec(&serde_json::json!({ "error": error })),
    };
    answer.unwrap_or_default() // default: an answer of numbers and texts always writes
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

/// soksak_layout_kinds returns the kinds table that the engine embeds (kinds.json) packed as (place << 32) | length, whose bytes the
/// host frees with soksak_layout_free: a host reads the tokens and the leaves of the table from the engine, its one source.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn soksak_layout_kinds() -> u64 {
    let mut answer = KINDS.as_bytes().to_vec();
    answer.shrink_to_fit();
    let (at, size) = (answer.as_mut_ptr() as u64, answer.len() as u64);
    std::mem::forget(answer);
    (at << 32) | size
}

/// kinds_json is the kinds table that the engine embeds, for a native host.
pub fn kinds_json() -> &'static str {
    KINDS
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
    // An input of a drawn tree solves it with the kinds table; an input of layout nodes solves them as given.
    let drawn = serde_json::from_slice::<serde_json::Value>(&input)
        .is_ok_and(|value| value.get("drawn").is_some());
    let mut answer = if drawn {
        solve_drawn_json(&input)
    } else {
        solve_json(&input)
    };
    drop(input);
    answer.shrink_to_fit();
    let (at, size) = (answer.as_mut_ptr() as u64, answer.len() as u64);
    std::mem::forget(answer);
    (at << 32) | size
}
