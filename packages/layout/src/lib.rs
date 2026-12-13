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
    /// The border width of each side, outside the padding; the answer gives those of the left and the top side as the inset of the node.
    #[serde(default)]
    pub border: [f32; 4],
    #[serde(default)]
    pub gap: f32,
    /// The gap between two lines of a holder that wraps or of columns; none is the gap.
    #[serde(default)]
    pub line_gap: Option<f32>,
    /// The room outside the box on each side; a side of none takes the free room of the main axis before the node (push).
    #[serde(default = "no_margin")]
    pub margin: [Option<f32>; 4],
    /// The place of the flow children along the main axis: start, center or between.
    #[serde(default = "start")]
    pub justify: String,
    /// The place of the node across the main axis of its holder, over the cross of the holder.
    #[serde(default)]
    pub align: Option<String>,
    /// The flow children stand from the end of the main axis.
    #[serde(default)]
    pub reverse: bool,
    /// The main size that a fill starts from; a fill of a basis gives way below it. None starts from 0.
    #[serde(default)]
    pub basis: Option<Basis>,
    /// Whether the node gives way on the main axis of its holder when the children need more than its room, down to its min.
    #[serde(default)]
    pub shrink: bool,
    /// The most size of the node on each axis.
    #[serde(default)]
    pub max: [Option<f32>; 2],
    /// The columns of a holder that places its children in a grid, row by row.
    #[serde(default)]
    pub columns: Option<Vec<Track>>,
    /// The offsets [top, right, bottom, left] of a node that stands out of the flow, from the inside of the border of its holder; an axis
    /// of no offset centers it there.
    #[serde(default)]
    pub place: Option<[Option<f32>; 4]>,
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

/// Basis is the main size that a fill starts from: a length or the content of the node.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Basis {
    Px(f32),
    Content,
}

/// Track is a column of a grid: a fixed length, the width of its content, a share of the room, a length that gives way to nothing, or
/// as many equal columns of at least a length as the room holds.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    Px(f32),
    Auto,
    Share,
    Shrink(f32),
    Repeat(f32),
}

fn no_margin() -> [Option<f32>; 4] {
    [Some(0.); 4]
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
    // A child of columns fills its cell in width and takes its height by the cross of its holder; nothing grows there.
    let in_grid = holder.is_some_and(|holder| holder.columns.is_some());
    // A fill on the main axis of the holder grows from its basis by its weight; a fill across it stretches (align-self stretch).
    let main_size = if along_row { node.width } else { node.height };
    let (grow, basis) = match (holder, main_size) {
        (Some(_), Size::Fill(weight)) if !in_grid => (
            weight,
            match node.basis {
                None => Dimension::length(0.),
                Some(Basis::Px(length)) => Dimension::length(length),
                Some(Basis::Content) => Dimension::auto(),
            },
        ),
        _ => (0., Dimension::auto()),
    };
    let length = |size: Size, main: bool| match size {
        Size::Px(px) => Dimension::length(px),
        // The root fills its seat; a fill on the main axis is its basis and grow; a fill across is the stretch of align-self.
        Size::Fill(_) if holder.is_none() => Dimension::percent(1.),
        Size::Fill(_) if !main => Dimension::auto(),
        _ => Dimension::auto(),
    };
    let cross_size = if along_row || in_grid {
        node.height
    } else {
        node.width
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
    let align_self = match (holder, cross_size, &node.align) {
        (Some(_), Size::Fill(_), _) => Some(AlignSelf::STRETCH),
        (_, _, Some(own)) => Some(align(own)?),
        _ => None,
    };
    let justify = match node.justify.as_str() {
        "start" => JustifyContent::FLEX_START,
        "center" => JustifyContent::CENTER,
        "between" => JustifyContent::SPACE_BETWEEN,
        other => {
            return Err(format!(
                "{}: justify {other} is not start, center or between",
                node.id
            ));
        }
    };
    let side = |at: usize| match node.place.and_then(|sides| sides[at]) {
        Some(offset) => LengthPercentageAuto::length(offset),
        None => LengthPercentageAuto::auto(),
    };
    let margin = |at: usize| match node.margin[at] {
        Some(length) => LengthPercentageAuto::length(length),
        None => LengthPercentageAuto::auto(),
    };
    let most = |at: usize| match node.max[at] {
        Some(length) => LengthPercentageAuto::length(length),
        None => LengthPercentageAuto::auto(),
    };
    let anchored = node.anchor.as_ref();
    let inset = |edge: &str, at: usize| match anchored {
        Some(anchor) if anchor.edge == edge => LengthPercentageAuto::length(anchor.offset),
        Some(_) => LengthPercentageAuto::auto(),
        None => side(at),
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
        display: if node.columns.is_some() {
            Display::Grid
        } else {
            Display::Flex
        },
        box_sizing: BoxSizing::BorderBox,
        position: if anchored.is_some() || node.place.is_some() {
            Position::Absolute
        } else {
            Position::Relative
        },
        inset: taffy::Rect {
            left: inset("left", 3),
            right: inset("right", 1),
            top: inset("top", 0),
            bottom: inset("bottom", 2),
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
        flex_direction: match (row, node.reverse) {
            (true, false) => FlexDirection::Row,
            (true, true) => FlexDirection::RowReverse,
            (false, false) => FlexDirection::Column,
            (false, true) => FlexDirection::ColumnReverse,
        },
        flex_wrap: if node.wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        flex_grow: grow,
        // A node gives way only when it says so or grows from a basis: a fixed or a content node keeps its size.
        flex_shrink: if node.shrink || (grow > 0. && node.basis.is_some()) {
            1.
        } else {
            0.
        },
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
            width: most(0),
            height: most(1),
        },
        padding: taffy::Rect {
            left: LengthPercentage::length(left),
            right: LengthPercentage::length(right),
            top: LengthPercentage::length(top),
            bottom: LengthPercentage::length(bottom),
        },
        margin: taffy::Rect {
            left: margin(3),
            right: margin(1),
            top: margin(0),
            bottom: margin(2),
        },
        border: taffy::Rect {
            left: LengthPercentage::length(node.border[3]),
            right: LengthPercentage::length(node.border[1]),
            top: LengthPercentage::length(node.border[0]),
            bottom: LengthPercentage::length(node.border[2]),
        },
        gap: taffy::Size {
            width: LengthPercentage::length(node.gap),
            // default: a holder of no gap of its own between its lines keeps the gap there.
            height: LengthPercentage::length(node.line_gap.unwrap_or(node.gap)),
        },
        align_items: align(&node.cross)?,
        align_self,
        justify_content: justify,
        grid_template_columns: node.columns.iter().flatten().map(column_of).collect(),
        // The lines share the free height of the holder, as a page holder of no align-content gives it; a reversed one keeps them packed.
        align_content: if node.reverse {
            AlignContent::FLEX_START
        } else {
            AlignContent::STRETCH
        },
        ..Style::default()
    })
}

/// The grid column of track.
fn column_of(track: &Track) -> taffy::GridTemplateComponent<String> {
    match *track {
        Track::Px(width) => length(width),
        Track::Auto => auto(),
        Track::Share => minmax(length(0.), fr(1.)),
        Track::Shrink(width) => minmax(length(0.), length(width)),
        Track::Repeat(least) => repeat(
            taffy::RepetitionCount::AutoFill,
            vec![minmax(length(least), fr(1.))],
        ),
    }
}

/// The leaf measures of the tree, by the taffy node of each leaf.
struct Leaf {
    size: [f32; 2],
}

fn build<'a>(
    taffy: &mut TaffyTree<Leaf>,
    node: &'a Node,
    holder: Option<&Node>,
    measures: &BTreeMap<String, [f32; 2]>,
    ids: &mut Vec<(NodeId, &'a Node)>,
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
    ids.push((id, node));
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
    place(&taffy, root, 0., 0., &mut rects, &ids, None)?;
    Ok(rects)
}

fn place(
    taffy: &TaffyTree<Leaf>,
    node: NodeId,
    x: f32,
    y: f32,
    rects: &mut BTreeMap<String, Rect>,
    ids: &[(NodeId, &Node)],
    holder: Option<(&Node, [f32; 4])>,
) -> Result<(), String> {
    let layout = taffy.layout(node).map_err(|error| error.to_string())?;
    let own = ids
        .iter()
        .find(|(id, _)| *id == node)
        .map(|(_, own)| *own)
        .ok_or("the solver placed a node of no layout")?;
    let (mut at_x, mut at_y) = (x + layout.location.x, y + layout.location.y);
    // A placed node of no offset on an axis stands in the middle of the inside of the border of its holder there.
    if let (Some([top, right, bottom, left]), Some((holder, [from_x, from_y, w, h]))) =
        (own.place, holder)
    {
        let [above, after, below, before] = holder.border;
        if left.is_none() && right.is_none() {
            at_x = from_x + before + (w - before - after - layout.size.width) / 2.;
        }
        if top.is_none() && bottom.is_none() {
            at_y = from_y + above + (h - above - below - layout.size.height) / 2.;
        }
    }
    let scrolls = taffy
        .style(node)
        .map(|style| style.overflow.y == Overflow::Scroll)
        .unwrap_or(false); // default: a built node has its style
    rects.insert(
        own.id.clone(),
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
            inset: [own.border[3], own.border[0]],
        },
    );
    for child in taffy.children(node).map_err(|error| error.to_string())? {
        place(
            taffy,
            child,
            at_x,
            at_y,
            rects,
            ids,
            Some((own, [at_x, at_y, layout.size.width, layout.size.height])),
        )?;
    }
    Ok(())
}

/// The kinds table of the generator (packages/layout/kinds.json): the layout of the look of each spec-drawn kind and of its modifiers.
const KINDS: &str = include_str!("../kinds.json");

/// Length is a length of a look: a token ("fill" for the room of the holder), the prop of the drawn node that holds it in points, or the
/// sum of tokens.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Length {
    Token(String),
    Prop { prop: String },
    Sum { sum: Vec<String> },
}

/// LookTrack is a column of a look: "fr", "auto" or a token, {shrink: token} or {fill: token}.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum LookTrack {
    Word(String),
    Shrink { shrink: String },
    Fill { fill: String },
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct KindLook {
    axis: Option<String>,
    gap: Option<String>,
    line_gap: Option<String>,
    /// The padding of each side; a side of null keeps that of the look under this one.
    padding: Option<[Option<Length>; 4]>,
    /// The border width of each side, null for a side of none.
    border: Option<[Option<String>; 4]>,
    /// The first child of its holder has no border on its top side.
    first_top: Option<bool>,
    margin: Option<[String; 4]>,
    push: Option<bool>,
    cross: Option<String>,
    align: Option<String>,
    justify: Option<String>,
    reverse: Option<bool>,
    grow: Option<bool>,
    /// The main size that a grow starts from: "content" or a token.
    basis: Option<String>,
    /// The axes on which the node gives way: width, height or both.
    shrink: Option<String>,
    width: Option<Length>,
    height: Option<Length>,
    min_height: Option<String>,
    min_width: Option<String>,
    max_height: Option<String>,
    max_width: Option<String>,
    scroll: Option<String>,
    wrap: Option<bool>,
    /// Each child of a holder that wraps grows from this length.
    wrap_basis: Option<String>,
    /// The width of the top border of each child after the first.
    between: Option<String>,
    square: Option<bool>,
    columns: Option<Vec<LookTrack>>,
    /// The offsets [top, right, bottom, left] of a node out of the flow, null for a side that holds it not.
    place: Option<[Option<String>; 4]>,
}

/// KindRange is the look of a kind while the room of its holder is narrower than below points.
#[derive(Clone, Debug, Deserialize)]
struct KindRange {
    below: f32,
    look: KindLook,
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
    /// The looks by the width of the holder, the narrowest first.
    #[serde(default)]
    ranges: Vec<KindRange>,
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

/// Lays the look over onto look: each field that over names takes its value, a padding side by side.
fn lay(look: &mut KindLook, over: &KindLook) {
    macro_rules! take {
        ($($field:ident),*) => { $(if over.$field.is_some() { look.$field = over.$field.clone(); })* };
    }
    take!(
        axis, gap, line_gap, border, first_top, margin, push, cross, align, justify, reverse, grow,
        basis, shrink, width, height, min_height, min_width, max_height, max_width, scroll, wrap,
        wrap_basis, between, square, columns, place
    );
    if let Some(sides) = &over.padding {
        let under = look.padding.get_or_insert_default();
        for (at, side) in sides.iter().enumerate() {
            if side.is_some() {
                under[at] = side.clone();
            }
        }
    }
}

/// The look of a drawn node: the look of its kind, that of the range that the room of its holder is in, and that of each modifier whose
/// prop holds, in their order, as the page cascades them.
fn look_of(kind: &Kind, drawn: &Drawn, range: Option<usize>) -> KindLook {
    let mut look = kind.look.clone();
    if let Some(range) = range.and_then(|at| kind.ranges.get(at)) {
        lay(&mut look, &range.look);
    }
    for modifier in &kind.modifiers {
        let holds = match (&modifier.value, prop_text(drawn, &modifier.prop)) {
            (Some(value), Some(text)) => *value == text,
            (None, Some(text)) => text == "true",
            _ => false,
        };
        if holds {
            lay(&mut look, &modifier.look);
        }
    }
    look
}

/// Table is what the nodes of a drawn tree read: the kinds, the length of each token, and the range of each node whose kind has ranges.
struct Table<'a> {
    kinds: &'a BTreeMap<String, Kind>,
    lengths: &'a BTreeMap<String, f32>,
    ranges: BTreeMap<String, usize>,
}

/// Holder is what a node reads of its holder.
struct Holder {
    along_row: bool,
    wrap_basis: Option<f32>,
    between: Option<f32>,
    first: bool,
}

/// A drawn tree as the layout nodes of the engine, its kinds read from the table and its tokens resolved to lengths.
fn node_of(drawn: &Drawn, table: &Table, holder: Option<Holder>) -> Result<Node, String> {
    let kind = table
        .kinds
        .get(&drawn.kind)
        .ok_or_else(|| format!("{}: kind {} has no layout", drawn.path, drawn.kind))?;
    let look = look_of(kind, drawn, table.ranges.get(&drawn.path).copied());
    let length = |token: &str| -> Result<f32, String> {
        if token == "u-0" {
            return Ok(0.);
        }
        table
            .lengths
            .get(token)
            .copied()
            .ok_or_else(|| format!("{}: the length {token} is not given", drawn.path))
    };
    let optional = |token: &Option<String>| token.as_deref().map(length).transpose();
    // A length of a prop is the one that the node gives; a node that gives none has none.
    let resolved = |declared: &Length| -> Result<Option<f32>, String> {
        Ok(match declared {
            Length::Token(token) => Some(length(token)?),
            Length::Prop { prop } => drawn
                .props
                .get(prop)
                .and_then(serde_json::Value::as_f64)
                .map(|given| given as f32),
            Length::Sum { sum } => Some(
                sum.iter()
                    .map(|token| length(token))
                    .sum::<Result<f32, String>>()?,
            ),
        })
    };
    let mut padding = [0f32; 4];
    for (at, side) in look.padding.iter().flatten().enumerate() {
        if let Some(side) = side {
            padding[at] = resolved(side)?.unwrap_or_default(); // default: a side of a prop that the node leaves out has no padding
        }
    }
    let mut border = [0f32; 4];
    for (at, side) in look.border.iter().flatten().enumerate() {
        border[at] = optional(side)?.unwrap_or_default(); // default: a side of no border has the width 0
    }
    let first = holder.as_ref().is_some_and(|holder| holder.first);
    if let Some(width) = holder.as_ref().and_then(|holder| holder.between)
        && !first
    {
        border[0] = width;
    }
    if look.first_top == Some(true) && first {
        border[0] = 0.;
    }
    let axis = look.axis.clone().unwrap_or_else(|| "row".into()); // default: a look of no direction is a row, as the page writes it
    let along_row = holder.as_ref().is_some_and(|holder| holder.along_row);
    let wrap_basis = holder.as_ref().and_then(|holder| holder.wrap_basis);
    let extent = |declared: &Option<Length>, main: bool| -> Result<Size, String> {
        // An item of a holder that wraps at a basis grows from it, over a width of its own.
        if main && wrap_basis.is_some() {
            return Ok(Size::Fill(1.));
        }
        match declared {
            Some(Length::Token(token)) if token == "fill" => return Ok(Size::Fill(1.)),
            Some(declared) => {
                if let Some(points) = resolved(declared)? {
                    return Ok(Size::Px(points));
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
    let height = extent(&look.height, !along_row && holder.is_some())?;
    // A square box is as wide as its fixed height.
    if look.square == Some(true)
        && let Size::Px(side) = height
    {
        width = Size::Px(side);
    }
    let basis = match (wrap_basis, look.basis.as_deref()) {
        (Some(basis), _) => Some(Basis::Px(basis)),
        (None, Some("content")) => Some(Basis::Content),
        (None, Some(token)) => Some(Basis::Px(length(token)?)),
        (None, None) => None,
    };
    let mut margin = no_margin();
    for (at, side) in look.margin.iter().flatten().enumerate() {
        margin[at] = Some(length(side)?);
    }
    if look.push == Some(true) {
        margin[3] = None;
    }
    let columns = look
        .columns
        .as_ref()
        .map(|tracks| {
            tracks
                .iter()
                .map(|track| {
                    Ok(match track {
                        LookTrack::Word(word) if word == "fr" => Track::Share,
                        LookTrack::Word(word) if word == "auto" => Track::Auto,
                        LookTrack::Word(token) => Track::Px(length(token)?),
                        LookTrack::Shrink { shrink } => Track::Shrink(length(shrink)?),
                        LookTrack::Fill { fill } => Track::Repeat(length(fill)?),
                    })
                })
                .collect::<Result<Vec<_>, String>>()
        })
        .transpose()?;
    let place = match &look.place {
        None => None,
        Some(sides) => {
            let mut offsets = [None; 4];
            for (at, side) in sides.iter().enumerate() {
                offsets[at] = optional(side)?;
            }
            Some(offsets)
        }
    };
    let (wrap_basis, between) = (optional(&look.wrap_basis)?, optional(&look.between)?);
    let children = if kind.holder {
        drawn
            .children
            .iter()
            .enumerate()
            .map(|(at, child)| {
                let holder = Holder {
                    along_row: axis == "row",
                    wrap_basis,
                    between,
                    first: at == 0,
                };
                node_of(child, table, Some(holder))
            })
            .collect::<Result<_, _>>()?
    } else {
        Vec::new()
    };
    Ok(Node {
        id: drawn.path.clone(),
        axis,
        padding,
        border,
        gap: optional(&look.gap)?.unwrap_or_default(), // default: a look of no gap has 0
        line_gap: optional(&look.line_gap)?,
        margin,
        justify: look.justify.clone().unwrap_or_else(start), // default: a look of no justify stacks from the start
        align: look.align.clone(),
        reverse: look.reverse == Some(true),
        basis,
        shrink: match look.shrink.as_deref() {
            Some("both") => true,
            Some("width") => along_row,
            Some("height") => !along_row,
            _ => false,
        },
        cross: look.cross.clone().unwrap_or_else(|| "stretch".into()), // default: a look of no align stretches, the page default
        width,
        height,
        min: [
            optional(&look.min_width)?.unwrap_or_default(), // default: a look of no min width has 0
            optional(&look.min_height)?.unwrap_or_default(), // default: a look of no min height has 0
        ],
        max: [optional(&look.max_width)?, optional(&look.max_height)?],
        columns,
        place,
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
    let drawn = with_parts(&root, &kinds);
    let mut table = Table {
        kinds: &kinds,
        lengths: &input.lengths,
        ranges: BTreeMap::new(),
    };
    // The range of a node follows the room of its holder, so the ranges settle from the root down, one level a pass. A holder whose width
    // follows its content could change its own range for ever: it is refused, as the page gives a container no width of its content.
    for _ in 0..=levels(&drawn) {
        let tree = node_of(&drawn, &table, None)?;
        let answer = solve_tree(input, &tree)?;
        let mut ranges = BTreeMap::new();
        ranges_of(&drawn, &tree, &kinds, &answer.rects, &mut ranges);
        if ranges == table.ranges {
            return Ok(answer);
        }
        table.ranges = ranges;
    }
    Err("the looks by width do not settle: a holder of one takes its width from its content".into())
}

/// The count of levels of a drawn tree.
fn levels(drawn: &Drawn) -> usize {
    // default: a node of no children is one level.
    1 + drawn.children.iter().map(levels).max().unwrap_or_default()
}

/// The range of each node of drawn whose kind has ranges: the narrowest whose width is above the room of its holder in rects. A node in
/// the look of its kind alone has none.
fn ranges_of(
    drawn: &Drawn,
    node: &Node,
    kinds: &BTreeMap<String, Kind>,
    rects: &BTreeMap<String, Rect>,
    ranges: &mut BTreeMap<String, usize>,
) {
    let room =
        rects[&node.id].w - node.padding[1] - node.padding[3] - node.border[1] - node.border[3];
    for (child, own) in drawn.children.iter().zip(&node.children) {
        // default: a kind of no layout was refused before.
        let looks = kinds.get(&child.kind).map(|kind| &kind.ranges);
        if let Some(at) = looks.and_then(|looks| looks.iter().position(|each| room < each.below)) {
            ranges.insert(child.path.clone(), at);
        }
        ranges_of(child, own, kinds, rects, ranges);
    }
}

/// solve_tree places tree by the measuring procedure: the natural boxes, and the heights of the leaves at another width than their own.
fn solve_tree(input: &DrawnInput, tree: &Node) -> Result<DrawnAnswer, String> {
    let mut leaves = Vec::new();
    leaves_of(tree, &mut leaves);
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
