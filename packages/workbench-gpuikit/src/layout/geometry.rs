//! The coordinates of a grid ([R6](../../../../packages/soksak/docs/layout.md#the-rules)): the rectangle of each card
//! from the lines and the corridors, the rules and the dividers of the boundaries, and the zone of a drop. Every
//! function here reads the plane that it takes and changes nothing.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use soksak_sok::json_write::Finite;

use super::grid::{option, value_text};
use super::outline::Rect;
use super::state::Axis;

/// A card of the grid: its id, the lines on each axis at which its rectangle starts and ends, and its attributes.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub id: String,
    pub c0: usize,
    pub c1: usize,
    pub r0: usize,
    pub r1: usize,
    pub fixed: bool,
    pub data: Option<Value>,
    /// The declared px sizes, finite where they entered the tree, so the card writes them into JSON as they are.
    pub width: Option<Finite>,
    pub height: Option<Finite>,
}

impl Cell {
    /// The line at which the card starts on `axis`.
    pub fn lo(&self, axis: Axis) -> usize {
        match axis {
            Axis::X => self.c0,
            Axis::Y => self.r0,
        }
    }

    /// The line at which the card ends on `axis`.
    pub fn hi(&self, axis: Axis) -> usize {
        match axis {
            Axis::X => self.c1,
            Axis::Y => self.r1,
        }
    }

    /// The px size that the card declares on `axis`, or `None` when it takes a share.
    pub fn size(&self, axis: Axis) -> Option<f64> {
        let size = match axis {
            Axis::X => self.width,
            Axis::Y => self.height,
        };
        size.map(|size| size.get().max(0.0))
    }

    /// The card as a reader of the grid receives it.
    pub fn to_json(&self) -> Value {
        let mut card = json!({"id": self.id, "c0": self.c0, "c1": self.c1, "r0": self.r0, "r1": self.r1, "fixed": self.fixed});
        if let Some(data) = &self.data {
            card["data"] = data.clone();
        }
        if let Some(width) = self.width {
            card["width"] = json!(width);
        }
        if let Some(height) = self.height {
            card["height"] = json!(height);
        }
        card
    }
}

/// The other axis.
pub fn other(axis: Axis) -> Axis {
    match axis {
        Axis::X => Axis::Y,
        Axis::Y => Axis::X,
    }
}

/// The index of an axis in a pair of values.
pub fn ix(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
    }
}

/// The number of frames between a card and each of its four lines (R5): each takes one corridor on its side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frames {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// Everything a coordinate depends on.
pub struct Plane<'a> {
    pub xs: &'a [f64],
    pub ys: &'a [f64],
    pub cards: &'a [Cell],
    pub width: f64,
    pub height: f64,
    pub gap: f64,
    pub min_width: f64,
    pub min_height: f64,
    pub frames: &'a HashMap<String, Frames>,
    /// The corridor of each axis that the grid laid its tree with; without it, the gap capped at what the plane holds.
    pub unit: Option<[f64; 2]>,
    /// The px position of each line per axis, as the grid laid its tree; without it, each line at its fraction.
    pub at: Option<&'a [Vec<f64>; 2]>,
}

impl Plane<'_> {
    fn lines(&self, axis: Axis) -> &[f64] {
        match axis {
            Axis::X => self.xs,
            Axis::Y => self.ys,
        }
    }

    fn extent(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.width,
            Axis::Y => self.height,
        }
    }
}

/// A side of a card on an axis: the line it starts at or the line it ends at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum End {
    Lo,
    Hi,
}

fn frame_side(frames: Option<&Frames>, axis: Axis, end: End) -> f64 {
    let Some(frames) = frames else { return 0.0 };
    match (axis, end) {
        (Axis::X, End::Lo) => frames.left,
        (Axis::X, End::Hi) => frames.right,
        (Axis::Y, End::Lo) => frames.top,
        (Axis::Y, End::Hi) => frames.bottom,
    }
}

/// The frames that a slot carries: the most frames of a card that starts on its lower line on that side, and the
/// most of a card that ends on its upper line on that side.
fn slot_frames(plane: &Plane, axis: Axis, slot: usize) -> f64 {
    if plane.frames.is_empty() {
        return 0.0;
    }
    let mut low: f64 = 0.0;
    let mut high: f64 = 0.0;
    for card in plane.cards {
        let frames = plane.frames.get(&card.id);
        if card.lo(axis) == slot {
            low = low.max(frame_side(frames, axis, End::Lo));
        }
        if card.hi(axis) == slot + 1 {
            high = high.max(frame_side(frames, axis, End::Hi));
        }
    }
    low + high
}

/// The line indices that at least one card references.
pub fn lines_read(plane: &Plane, axis: Axis) -> HashSet<usize> {
    let mut read = HashSet::new();
    for card in plane.cards {
        read.insert(card.lo(axis));
        read.insert(card.hi(axis));
    }
    read
}

/// The corridor of an axis: the gap capped at the extent over the lines and the frames that take one (R5).
pub fn corridor(plane: &Plane, axis: Axis, read: &HashSet<usize>) -> f64 {
    if let Some(unit) = plane.unit {
        return unit[ix(axis)];
    }
    let count = plane.lines(axis).len();
    let mut real = read.len() as f64;
    if read.contains(&0) {
        real -= 1.0;
    }
    if read.contains(&(count - 1)) {
        real -= 1.0;
    }
    for slot in 0..count - 1 {
        real += slot_frames(plane, axis, slot);
    }
    if real <= 0.0 {
        return plane.gap;
    }
    plane.gap.min(plane.extent(axis).max(0.0) / real)
}

/// How far the edge of a card stands from the line `index`: nothing at the border of the plane, half a corridor
/// elsewhere.
pub fn inset(plane: &Plane, axis: Axis, index: usize, end: End, read: &HashSet<usize>) -> f64 {
    let last = plane.lines(axis).len() - 1;
    let flush = match end {
        End::Lo => index == 0,
        End::Hi => index == last,
    };
    if flush {
        0.0
    } else {
        corridor(plane, axis, read) / 2.0
    }
}

/// Half the corridor of an axis.
pub fn half_corridor(plane: &Plane, axis: Axis) -> f64 {
    corridor(plane, axis, &lines_read(plane, axis)) / 2.0
}

/// How far the edge of a card on a side stands from its line: the inset of the line and one corridor for each
/// frame of the card on that side.
pub fn card_inset(plane: &Plane, axis: Axis, card: &Cell, end: End, read: &HashSet<usize>) -> f64 {
    let line = match end {
        End::Lo => card.lo(axis),
        End::Hi => card.hi(axis),
    };
    inset(plane, axis, line, end, read)
        + frame_side(plane.frames.get(&card.id), axis, end) * corridor(plane, axis, read)
}

fn corridor_of(plane: &Plane, axis: Axis, slot: usize, read: &HashSet<usize>) -> f64 {
    inset(plane, axis, slot, End::Lo, read)
        + inset(plane, axis, slot + 1, End::Hi, read)
        + slot_frames(plane, axis, slot) * corridor(plane, axis, read)
}

/// The px size each slot declares: the largest size of a card that spans exactly that slot.
pub fn held_sizes(plane: &Plane, axis: Axis) -> Vec<Option<f64>> {
    let mut held = vec![None; plane.lines(axis).len() - 1];
    for card in plane.cards {
        if card.hi(axis) - card.lo(axis) != 1 {
            continue;
        }
        let Some(size) = card.size(axis) else {
            continue;
        };
        let slot = card.lo(axis);
        held[slot] = Some(held[slot].map_or(size, |kept: f64| kept.max(size)));
    }
    held
}

/// Whether the plane holds what the slots on this axis declare. An axis where no slot shares never holds them.
pub fn holds_sizes(plane: &Plane, axis: Axis) -> bool {
    let lines = plane.lines(axis);
    let read = lines_read(plane, axis);
    let held = held_sizes(plane, axis);
    let (mut asked, mut taken, mut shared, mut floor) = (0.0, 0.0, 0.0, 0.0);
    for (i, size) in held.iter().enumerate() {
        match size {
            Some(size) => {
                asked += size;
                taken += corridor_of(plane, axis, i, &read);
            }
            None => {
                shared += lines[i + 1] - lines[i];
                floor += corridor_of(plane, axis, i, &read);
            }
        }
    }
    if shared > 1e-9 {
        floor += match axis {
            Axis::X => plane.min_width,
            Axis::Y => plane.min_height,
        };
    }
    shared > 1e-9 && plane.extent(axis) - asked - taken >= floor
}

/// The px that one unit of span of a sharing slot is worth.
pub fn share_per_span(plane: &Plane, axis: Axis) -> f64 {
    plane.extent(axis).max(0.0)
}

/// Every line position in px, index for index with the lines.
pub fn line_positions(plane: &Plane, axis: Axis) -> Vec<f64> {
    if let Some(at) = plane.at {
        return at[ix(axis)].clone();
    }
    let lines = plane.lines(axis);
    let each = plane.extent(axis).max(0.0);
    let mut out = vec![0.0];
    for i in 0..lines.len() - 1 {
        let last = out[out.len() - 1];
        out.push(last + (lines[i + 1] - lines[i]) * each);
    }
    out
}

/// The positions and the insets of the lines of one axis.
pub struct Axle {
    pub at: Vec<f64>,
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
    pub unit: f64,
}

/// The axles of both axes and the frames of the cards.
pub struct Frame<'a> {
    pub axles: [Axle; 2],
    pub frames: &'a HashMap<String, Frames>,
}

/// The positions and the insets of the lines of both axes, computed once for many rectangles.
pub fn frame_of<'a>(plane: &Plane<'a>) -> Frame<'a> {
    let axle = |axis: Axis| {
        let count = plane.lines(axis).len();
        let read = lines_read(plane, axis);
        Axle {
            at: line_positions(plane, axis),
            lo: (0..count)
                .map(|i| inset(plane, axis, i, End::Lo, &read))
                .collect(),
            hi: (0..count)
                .map(|i| inset(plane, axis, i, End::Hi, &read))
                .collect(),
            unit: corridor(plane, axis, &read),
        }
    };
    Frame {
        axles: [axle(Axis::X), axle(Axis::Y)],
        frames: plane.frames,
    }
}

/// The rectangle of one card from a frame.
pub fn rect_in(frame: &Frame, card: &Cell) -> Rect {
    let frames = frame.frames.get(&card.id);
    let (x, w) = span(
        &frame.axles[0],
        card.c0,
        card.c1,
        frame_side(frames, Axis::X, End::Lo),
        frame_side(frames, Axis::X, End::Hi),
    );
    let (y, h) = span(
        &frame.axles[1],
        card.r0,
        card.r1,
        frame_side(frames, Axis::Y, End::Lo),
        frame_side(frames, Axis::Y, End::Hi),
    );
    Rect { x, y, w, h }
}

/// One axis of a rectangle: the start and the size, inset by one corridor for each frame on each side. A card whose
/// two lines stand at one place is drawn at no size in the middle of its slots.
fn span(axle: &Axle, lo: usize, hi: usize, frames_lo: f64, frames_hi: f64) -> (f64, f64) {
    let near = axle.at[lo] + axle.lo[lo] + frames_lo * axle.unit;
    let far = axle.at[hi] - axle.hi[hi] - frames_hi * axle.unit;
    if far >= near - 1e-6 {
        return (near, (far - near).max(0.0));
    }
    ((axle.at[lo] + axle.at[hi]) / 2.0, 0.0)
}

/// The cards that span across a line.
pub fn crossing<'a>(plane: &Plane<'a>, axis: Axis, line: usize) -> Vec<&'a Cell> {
    plane
        .cards
        .iter()
        .filter(|card| card.lo(axis) < line && card.hi(axis) > line)
        .collect()
}

/// The stretches of a line, in lines of the other axis, where a card ends on it and another starts.
fn boundary_spans(plane: &Plane, axis: Axis, line: usize) -> Vec<(usize, usize)> {
    let down = other(axis);
    let before = cover(
        plane.cards.iter().filter(|card| card.hi(axis) == line),
        down,
    );
    let after = cover(
        plane.cards.iter().filter(|card| card.lo(axis) == line),
        down,
    );
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < before.len() && j < after.len() {
        let start = before[i].0.max(after[j].0);
        let end = before[i].1.min(after[j].1);
        if end > start {
            out.push((start, end));
        }
        if before[i].1 < after[j].1 {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// The spans that cards cover on `axis`, sorted and merged.
fn cover<'a>(cards: impl Iterator<Item = &'a Cell>, axis: Axis) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = cards.map(|card| (card.lo(axis), card.hi(axis))).collect();
    if spans.is_empty() {
        return spans;
    }
    spans.sort_by_key(|span| span.0);
    let mut out = vec![spans[0]];
    for span in spans {
        let last = out.len() - 1;
        if span.0 <= out[last].1 {
            out[last].1 = out[last].1.max(span.1);
        } else {
            out.push(span);
        }
    }
    out
}

const AXES: [Axis; 2] = [Axis::X, Axis::Y];

/// The lines between the first and the last of an axis, each with its position.
fn interior(along: &[f64]) -> impl Iterator<Item = (usize, f64)> + '_ {
    along
        .iter()
        .copied()
        .enumerate()
        .skip(1)
        .take(along.len().saturating_sub(2))
}

/// A rule to draw on an interior line of axis: virtual, one across the whole plane, or solid, a stretch where cards break on the
/// line, with its key, its line and its rectangle in plane points, one point wide across the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub key: String,
    pub axis: Axis,
    pub line: usize,
    pub solid: bool,
    pub rect: Rect,
}

/// The rules to draw: one virtual rule across the plane for each interior line, and one solid rule for each
/// stretch of it where cards break on it.
pub fn rule_list(plane: &Plane) -> Vec<Rule> {
    let mut out = Vec::new();
    let frame = frame_of(plane);
    for axis in AXES {
        let along = &frame.axles[ix(axis)].at;
        let across = match axis {
            Axis::X => plane.height,
            Axis::Y => plane.width,
        };
        let down = other(axis);
        let half = half_corridor(plane, down);
        let hold = |v: f64| v.max(0.0).min(across);
        let (tag, mark) = match axis {
            Axis::X => ("vx", "sx"),
            Axis::Y => ("vy", "sy"),
        };
        // The rectangle of a rule at the place at on its line, from start for length across it.
        let rect = |at: f64, start: f64, length: f64| match axis {
            Axis::X => Rect {
                x: at,
                y: start,
                w: 1.,
                h: length,
            },
            Axis::Y => Rect {
                x: start,
                y: at,
                w: length,
                h: 1.,
            },
        };
        for (line, place) in interior(along) {
            let at = place - 0.5;
            out.push(Rule {
                key: format!("{tag}:{line}"),
                axis,
                line,
                solid: false,
                rect: rect(at, 0., across),
            });
            let cross = &frame.axles[ix(down)];
            for (from, to) in boundary_spans(plane, axis, line) {
                let start = hold(cross.at[from] + cross.lo[from] - half);
                let end = hold(cross.at[to] - cross.hi[to] + half);
                out.push(Rule {
                    key: format!("{mark}:{line}:{from}"),
                    axis,
                    line,
                    solid: true,
                    rect: rect(at, start, end - start),
                });
            }
        }
    }
    out
}

/// The rules to draw as a reader of the grid receives them, `{key, axis, line, virtual, x, y, w, h}`, the width of a rule across
/// its line 1 and the start of a virtual rule 0, as integers. A number that JSON cannot carry is refused with its path,
/// `rules[<index>].<member>`.
pub fn rules(plane: &Plane) -> Result<Vec<Value>, String> {
    rule_list(plane)
        .into_iter()
        .enumerate()
        .map(|(index, rule)| {
            let at = |member: &str, value: f64| -> Result<Value, String> {
                Ok(json!(Finite::at(&format!("rules[{index}].{member}"), value)?))
            };
            let Rect { x, y, w, h } = rule.rect;
            let (x, y, w, h) = match (rule.axis, rule.solid) {
                (Axis::X, false) => (at("x", x)?, json!(0), json!(1), at("h", h)?),
                (Axis::X, true) => (at("x", x)?, at("y", y)?, json!(1), at("h", h)?),
                (Axis::Y, false) => (json!(0), at("y", y)?, at("w", w)?, json!(1)),
                (Axis::Y, true) => (at("x", x)?, at("y", y)?, at("w", w)?, json!(1)),
            };
            Ok(json!({
                "key": rule.key, "axis": rule.axis.name(), "line": rule.line, "virtual": !rule.solid,
                "x": x, "y": y, "w": w, "h": h,
            }))
        })
        .collect()
}

/// The grab areas of the boundaries: one for each stretch where cards break on a line, as wide as the larger of
/// the gap and the grab size. A number that JSON cannot carry is refused with its path, `dividers[<index>].<member>`.
pub fn dividers(plane: &Plane, grab_size: f64) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    let hit = plane.gap.max(grab_size);
    let frame = frame_of(plane);
    for axis in AXES {
        let along = &frame.axles[ix(axis)].at;
        let cross = &frame.axles[ix(other(axis))];
        let name = axis.name();
        for (line, place) in interior(along) {
            for (from, to) in boundary_spans(plane, axis, line) {
                let start = cross.at[from] + cross.lo[from];
                let end = cross.at[to] - cross.hi[to];
                let run = (end - start).max(0.0);
                let middle = place - hit / 2.0;
                let at = format!("dividers[{}]", out.len());
                out.push(match axis {
                    Axis::X => json!({"key": format!("x:{line}:{from}"), "axis": name, "line": line, "x": Finite::at(&format!("{at}.x"), middle)?, "y": Finite::at(&format!("{at}.y"), start)?, "w": Finite::at(&format!("{at}.w"), hit)?, "h": Finite::at(&format!("{at}.h"), run)?}),
                    Axis::Y => json!({"key": format!("y:{line}:{from}"), "axis": name, "line": line, "x": Finite::at(&format!("{at}.x"), start)?, "y": Finite::at(&format!("{at}.y"), middle)?, "w": Finite::at(&format!("{at}.w"), run)?, "h": Finite::at(&format!("{at}.h"), hit)?}),
                });
            }
        }
    }
    Ok(out)
}

/// Where a drop at the point lands: the card under it and its centre or the nearest side of its body. The options
/// are judged before the point: a chrome height that is no finite number from zero and an `edge` outside `0..0.5`
/// are refused.
pub fn zone_at(plane: &Plane, x: f64, y: f64, options: &Value) -> Result<Option<Value>, String> {
    let header = option(options, "headerPx", 0.0)?;
    let footer = option(options, "footerPx", 0.0)?;
    let edge = match options.get("edge") {
        None | Some(Value::Null) => 0.25,
        Some(value) => match value.as_f64() {
            Some(edge) if (0.0..=0.5).contains(&edge) => edge,
            _ => {
                return Err(format!(
                    "soksak: edge is {}; use a finite number from 0 to 0.5",
                    value_text(value)
                ));
            }
        },
    };
    if !x.is_finite() || !y.is_finite() {
        return Ok(None);
    }
    let frame = frame_of(plane);
    let centre_only = options.get("centreOnly").and_then(Value::as_str);
    for card in plane.cards {
        let r = rect_in(&frame, card);
        if x < r.x || x > r.x + r.w || y < r.y || y > r.y + r.h {
            continue;
        }
        let hit = |zone: &str| Ok(Some(json!({"id": card.id, "zone": zone})));
        if centre_only == Some(card.id.as_str()) {
            return hit("centre");
        }
        let top = r.y + header;
        let bottom = r.y + r.h - footer;
        if bottom <= top || y < top || y > bottom {
            return hit("centre");
        }
        if r.w <= 0.0 {
            return hit("centre");
        }
        let px = (x - r.x) / r.w;
        let py = (y - top) / (bottom - top);
        if px > edge && px < 1.0 - edge && py > edge && py < 1.0 - edge {
            return hit("centre");
        }
        let nearest = px.min(1.0 - px).min(py).min(1.0 - py);
        let zone = if nearest == px {
            "left"
        } else if nearest == 1.0 - px {
            "right"
        } else if nearest == py {
            "top"
        } else {
            "bottom"
        };
        return hit(zone);
    }
    Ok(None)
}
