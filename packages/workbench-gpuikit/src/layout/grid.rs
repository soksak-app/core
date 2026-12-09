//! A grid over a slicing tree ([soksak](../../../../packages/soksak/docs/layout.md)). The state is the canonical
//! slicing tree of the plane; after every change the grid lays the tree into the plane and derives from it the lines
//! `xs` and `ys` and each card as a span of indices into them, so two cards that meet read one line (R1). The
//! operations of the structure change the tree through the primitives of `cuts`; a boundary drag changes the shares of
//! the cuts whose seams stand on its line. `geometry` computes the coordinates.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use soksak_sok::json_write::Finite;

use super::cuts::{self, Input, Side, unknown_side};
use super::geometry::{self, Cell, End, Frames, Plane, ix, other};
use super::number::text;
use super::outline::Rect;
use super::state::{Axis, Card, Node, read_state};
use super::tree_arena::{Arena, Item, Kid, NodeId};

/// The distance under which two coordinates are one line (R1).
const EPS: f64 = 1e-9;

/// A rectangle by its edges: in fractions of the plane, or the insets of a node from its slot in px.
#[derive(Clone, Copy, Debug, Default)]
struct Extent {
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

impl Extent {
    fn lo(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.x0,
            Axis::Y => self.y0,
        }
    }

    fn hi(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.x1,
            Axis::Y => self.y1,
        }
    }

    fn with(mut self, axis: Axis, lo: f64, hi: f64) -> Extent {
        match axis {
            Axis::X => {
                self.x0 = lo;
                self.x1 = hi;
            }
            Axis::Y => {
                self.y0 = lo;
                self.y1 = hi;
            }
        }
        self
    }
}

/// The px size that a node keeps on an axis: the sizes that its cards declare, which a plane that cannot draw them
/// scales, and its corridors, frames and heads, which it does not.
#[derive(Clone, Copy)]
struct Kept {
    px: f64,
    cost: f64,
}

/// The lines of coordinates: coordinates within EPS of the line before are that line (R1).
fn lines_of(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = Vec::new();
    for v in values {
        if out.last().is_none_or(|last| v - last >= EPS) {
            out.push(v);
        }
    }
    out
}

/// The index of the line of `v`: the last line at or below `v` within EPS.
fn line_of(lines: &[f64], v: f64) -> usize {
    let (mut lo, mut hi) = (0, lines.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if lines[mid] > v + EPS {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo.saturating_sub(1)
}

/// A number option: a finite number from zero; another value is refused with the name of the option.
pub fn measure(name: &str, px: f64) -> Result<f64, String> {
    if px.is_finite() && px >= 0.0 {
        Ok(px)
    } else {
        Err(format!(
            "soksak: {name} is {}; use a finite number from 0",
            text(px)
        ))
    }
}

/// The text of a value in a refusal: a number as JavaScript writes it, another value as JSON.
pub fn value_text(value: &Value) -> String {
    match value.as_f64() {
        Some(number) => text(number),
        None => json_text(value),
    }
}

/// The number option `name` of `options`: its default when it is absent or null, and refused when it is no finite
/// number from zero.
pub fn option(options: &Value, name: &str, fallback: f64) -> Result<f64, String> {
    match options.get(name) {
        None | Some(Value::Null) => Ok(fallback),
        Some(value) => match value.as_f64() {
            Some(px) => measure(name, px),
            None => Err(format!(
                "soksak: {name} is {}; use a finite number from 0",
                value_text(value)
            )),
        },
    }
}

/// The text of a value in a refusal, as JSON writes it.
fn json_text(value: &Value) -> String {
    value.to_string()
}

/// The text of a value as a string of the library writes it.
fn plain_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => match number.as_f64() {
            Some(number) => text(number),
            None => number.to_string(),
        },
        Value::Null => "null".into(),
        Value::Bool(flag) => flag.to_string(),
        other => json_text(other),
    }
}

/// The node of a value that names one: `{card, data?, fixed?, width?, height?}`, `{box, data?, inner}` or
/// `{cut, kids}`.
pub fn node_of(value: &Value) -> Result<Node, String> {
    let refused = || {
        format!(
            "soksak: the node {} is not a card, a box or a cut",
            json_text(value)
        )
    };
    if let Some(id) = value.get("card").and_then(Value::as_str) {
        return Ok(Node::Card(Card {
            id: id.to_string(),
            data: value.get("data").cloned(),
            // default: a card without the member fixed is not fixed ({card, fixed?}).
            fixed: value.get("fixed").and_then(Value::as_bool).unwrap_or(false),
            width: value
                .get("width")
                .and_then(Value::as_f64)
                .map(|width| Finite::at("card.width", width))
                .transpose()?,
            height: value
                .get("height")
                .and_then(Value::as_f64)
                .map(|height| Finite::at("card.height", height))
                .transpose()?,
        }));
    }
    if let Some(id) = value.get("box").and_then(Value::as_str) {
        let inner = node_of(value.get("inner").ok_or_else(refused)?)?;
        return Ok(Node::Box {
            id: id.to_string(),
            data: value.get("data").cloned(),
            inner: Box::new(inner),
        });
    }
    if let (Some(axis), Some(kids)) = (
        value
            .get("cut")
            .and_then(Value::as_str)
            .and_then(Axis::parse),
        value.get("kids").and_then(Value::as_array),
    ) {
        let kids = kids
            .iter()
            .map(|kid| {
                Ok((
                    kid.get("share")
                        .and_then(Value::as_f64)
                        .ok_or_else(refused)?,
                    node_of(kid.get("node").ok_or_else(refused)?)?,
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        return Ok(Node::Cut { axis, kids });
    }
    Err(refused())
}

/// The target of an insert: an id, or the ids that neighbouring kids of one cut hold.
pub fn target_of(value: &Value) -> Vec<String> {
    match value {
        Value::Array(ids) => ids
            .iter()
            .map(|id| id.as_str().map_or_else(|| json_text(id), str::to_string))
            .collect(),
        Value::String(id) => vec![id.clone()],
        other => vec![json_text(other)],
    }
}

/// A grid of the layout library.
#[derive(Clone)]
pub struct Grid {
    arena: Arena,
    root: NodeId,
    xs: Vec<f64>,
    ys: Vec<f64>,
    list: Vec<Cell>,
    by_id: HashMap<String, usize>,
    leaves: HashMap<String, NodeId>,
    boxes: HashMap<String, NodeId>,
    at: HashMap<NodeId, [usize; 4]>,
    spots: HashMap<NodeId, Extent>,
    insets: HashMap<NodeId, Extent>,
    /// The node that holds a node: a cut with the index of the node among its kids, or a box with `None`.
    up: HashMap<NodeId, (NodeId, Option<usize>)>,
    unit: [f64; 2],
    lines_at: Option<[Vec<f64>; 2]>,
    above: HashMap<String, f64>,
    card_frames: HashMap<String, Frames>,
    heads: HashMap<String, f64>,
    w: f64,
    h: f64,
    seq: u64,
    gap: f64,
    min_w: f64,
    min_h: f64,
    grab: f64,
    snap_at: f64,
    snap_merge: bool,
    frames_none: bool,
    /// The plane state that a dock of the window sidebars left and the sides it arranged, when it refused a side, so
    /// an arrangement of the same sides on the same plane state is not attempted again.
    pub(super) dock_refused: Option<(String, Vec<String>)>,
}

impl Grid {
    /// A grid of `state`, or of one card `card` without one, with `options` (`gap`, `minWidth`, `minHeight`,
    /// `grabSize`, `snapDistance`, `snap`, `frames`, `width`, `height`). An absent or null option takes its default;
    /// a number option that is no finite number from zero, a snap that is none of `merge` and `off`, a frame mode
    /// that is none of `corridor` and `none` and a state that is no canonical tree are refused.
    pub fn new(state: Option<&Value>, options: &Value) -> Result<Grid, String> {
        let mut grid = Grid {
            arena: Arena::default(),
            root: 0,
            xs: vec![0.0, 1.0],
            ys: vec![0.0, 1.0],
            list: Vec::new(),
            by_id: HashMap::new(),
            leaves: HashMap::new(),
            boxes: HashMap::new(),
            at: HashMap::new(),
            spots: HashMap::new(),
            insets: HashMap::new(),
            up: HashMap::new(),
            unit: [0.0, 0.0],
            lines_at: None,
            above: HashMap::new(),
            card_frames: HashMap::new(),
            heads: HashMap::new(),
            w: 0.0,
            h: 0.0,
            seq: 0,
            gap: option(options, "gap", 24.0)?,
            min_w: option(options, "minWidth", 96.0)?,
            min_h: option(options, "minHeight", 96.0)?,
            grab: option(options, "grabSize", 11.0)?,
            snap_at: option(options, "snapDistance", 7.0)?,
            snap_merge: true,
            frames_none: false,
            dock_refused: None,
        };
        if let Some(mode) = options.get("snap").filter(|mode| !mode.is_null()) {
            grid.set_snap(mode)?;
        }
        grid.frames_none = match options.get("frames") {
            None | Some(Value::Null) => false,
            Some(mode) => frame_mode(mode)?,
        };
        let (width, height) = (
            option(options, "width", 0.0)?,
            option(options, "height", 0.0)?,
        );
        grid.resize(width, height)?;
        let root = match state {
            Some(state) => read_state(state)?,
            None => Node::Card(Card {
                id: "card".into(),
                data: None,
                fixed: false,
                width: None,
                height: None,
            }),
        };
        grid.load(&root);
        grid.commit();
        Ok(grid)
    }

    // ---- options --------------------------------------------------------------------------------------------

    pub fn gap(&self) -> f64 {
        self.gap
    }

    /// Sets the gap; a value that is no finite number from zero is refused and changes nothing. The fractions stay.
    pub fn set_gap(&mut self, px: f64) -> Result<(), String> {
        self.gap = measure("gap", px)?;
        if !self.list.is_empty() {
            self.derive();
        }
        Ok(())
    }

    pub fn min_width(&self) -> f64 {
        self.min_w
    }

    /// Sets the option; a value that is no finite number from zero is refused and changes nothing.
    pub fn set_min_width(&mut self, px: f64) -> Result<(), String> {
        self.min_w = measure("minWidth", px)?;
        Ok(())
    }

    pub fn min_height(&self) -> f64 {
        self.min_h
    }

    /// Sets the option; a value that is no finite number from zero is refused and changes nothing.
    pub fn set_min_height(&mut self, px: f64) -> Result<(), String> {
        self.min_h = measure("minHeight", px)?;
        Ok(())
    }

    pub fn grab_size(&self) -> f64 {
        self.grab
    }

    /// Sets the option; a value that is no finite number from zero is refused and changes nothing.
    pub fn set_grab_size(&mut self, px: f64) -> Result<(), String> {
        self.grab = measure("grabSize", px)?;
        Ok(())
    }

    pub fn snap_distance(&self) -> f64 {
        self.snap_at
    }

    /// Sets the option; a value that is no finite number from zero is refused and changes nothing.
    pub fn set_snap_distance(&mut self, px: f64) -> Result<(), String> {
        self.snap_at = measure("snapDistance", px)?;
        Ok(())
    }

    pub fn snap(&self) -> &'static str {
        if self.snap_merge { "merge" } else { "off" }
    }

    /// Sets the snap mode; a value that is none of `merge` and `off` is refused and changes nothing.
    pub fn set_snap(&mut self, mode: &Value) -> Result<(), String> {
        match mode.as_str() {
            Some("merge") => self.snap_merge = true,
            Some("off") => self.snap_merge = false,
            _ => {
                return Err(format!(
                    "soksak: snap is {}; use \"merge\" or \"off\"",
                    json_text(mode)
                ));
            }
        }
        Ok(())
    }

    pub fn frames(&self) -> &'static str {
        if self.frames_none { "none" } else { "corridor" }
    }

    /// Sets what the frame of a box takes and keeps every fraction; a value that is no frame mode is refused.
    pub fn set_frames(&mut self, mode: &Value) -> Result<(), String> {
        self.frames_none = frame_mode(mode)?;
        if !self.list.is_empty() {
            self.derive();
        }
        Ok(())
    }

    fn min_on(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.min_w,
            Axis::Y => self.min_h,
        }
    }

    // ---- the tree -------------------------------------------------------------------------------------------

    fn load(&mut self, root: &Node) {
        self.arena = Arena::default();
        self.root = self.arena.add_node(root);
        self.derive();
    }

    /// Lays the tree into the plane and derives the lines and the cells. The corridor narrows when the plane cannot
    /// hold the gaps, so the tree is laid again with the corridor that the first lines give, and a cut that still
    /// cannot hold its corridors narrows the corridor of its axis by halves, down to none.
    fn derive(&mut self) {
        let sized = self.w > 0.0 && self.h > 0.0;
        let mut unit = if sized {
            [self.gap, self.gap]
        } else {
            [0.0, 0.0]
        };
        let mut pass = 0;
        loop {
            let crowded = self.lay(unit, sized);
            if !sized {
                break;
            }
            let next = if pass == 0 {
                let plane = Plane {
                    unit: None,
                    ..self.plane()
                };
                [
                    2.0 * geometry::half_corridor(&plane, Axis::X),
                    2.0 * geometry::half_corridor(&plane, Axis::Y),
                ]
            } else {
                let narrow = |u: f64, crowded: bool| {
                    if !crowded {
                        u
                    } else if u < 1e-3 {
                        0.0
                    } else {
                        u / 2.0
                    }
                };
                [narrow(unit[0], crowded[0]), narrow(unit[1], crowded[1])]
            };
            if next == unit {
                break;
            }
            unit = next;
            pass += 1;
        }
        self.unit = unit;
    }

    fn head_of(&self, id: &str) -> f64 {
        // default: a node without a recorded head has no header above it.
        self.heads.get(id).copied().unwrap_or(0.0)
    }

    /// The px that the frame of a box takes on each axis at the corridor `unit`.
    fn frame_in(&self, unit: [f64; 2]) -> [f64; 2] {
        if self.frames_none { [0.0, 0.0] } else { unit }
    }

    fn held_of(&self, arena: &Arena, node: NodeId, axis: Axis, unit: [f64; 2]) -> Option<f64> {
        self.kept_of(arena, node, axis, unit)
            .map(|kept| kept.px + kept.cost)
    }

    fn kept_of(&self, arena: &Arena, node: NodeId, axis: Axis, unit: [f64; 2]) -> Option<Kept> {
        match arena.get(node) {
            Item::Card(card) => card.size(axis).map(|px| Kept { px, cost: 0.0 }),
            Item::Box { id, inner, .. } => {
                let inner = self.kept_of(arena, *inner, axis, unit)?;
                let own = match axis {
                    Axis::X => 2.0 * unit[0],
                    Axis::Y => unit[1] + self.head_of(id),
                };
                Some(Kept {
                    px: inner.px,
                    cost: inner.cost + own,
                })
            }
            Item::Cut { axis: along, kids } => {
                let kept: Vec<Option<Kept>> = kids
                    .iter()
                    .map(|kid| self.kept_of(arena, kid.node, axis, unit))
                    .collect();
                if *along == axis {
                    let mut sum = Kept {
                        px: 0.0,
                        cost: (kids.len() as f64 - 1.0) * unit[ix(axis)],
                    };
                    for kid in kept {
                        let kid = kid?;
                        sum.px += kid.px;
                        sum.cost += kid.cost;
                    }
                    return Some(sum);
                }
                let mut most: Option<Kept> = None;
                for kid in kept.into_iter().flatten() {
                    if most.is_none_or(|most| kid.px + kid.cost > most.px + most.cost) {
                        most = Some(kid);
                    }
                }
                most
            }
        }
    }

    /// The px of the frames and heads of the boxes that hold a node whole on an axis.
    fn frame_of(&self, arena: &Arena, node: NodeId, axis: Axis, unit: [f64; 2]) -> f64 {
        let Item::Box { id, inner, .. } = arena.get(node) else {
            return 0.0;
        };
        let frame = self.frame_in(unit);
        self.frame_of(arena, *inner, axis, unit)
            + match axis {
                Axis::X => 2.0 * frame[0],
                Axis::Y => frame[1] + self.head_of(id),
            }
    }

    /// The px that a node takes on an axis at no size of its cards: its corridors, px sizes, frames and heads.
    fn cost_of(&self, arena: &Arena, node: NodeId, axis: Axis, unit: [f64; 2]) -> f64 {
        if let Some(held) = self.held_of(arena, node, axis, unit) {
            return held;
        }
        match arena.get(node) {
            Item::Card(_) => 0.0,
            Item::Box { id, inner, .. } => {
                let frame = self.frame_in(unit);
                self.cost_of(arena, *inner, axis, unit)
                    + match axis {
                        Axis::X => 2.0 * frame[0],
                        Axis::Y => frame[1] + self.head_of(id),
                    }
            }
            Item::Cut { axis: along, kids } => {
                let costs = kids
                    .iter()
                    .map(|kid| self.cost_of(arena, kid.node, axis, unit));
                if *along != axis {
                    return costs.fold(f64::NEG_INFINITY, f64::max);
                }
                costs.sum::<f64>() + (kids.len() as f64 - 1.0) * unit[ix(axis)]
            }
        }
    }

    /// The px size of each kid of a cut along its axis, from the room inside the cut, or `None` when the room does
    /// not hold the costs of the kids.
    fn kid_sizes(&self, node: NodeId, room: f64, unit: [f64; 2]) -> Option<Vec<f64>> {
        let arena = &self.arena;
        let axis = arena.axis(node);
        let kids = arena.kids(node);
        let n = kids.len();
        let held: Vec<Option<Kept>> = kids
            .iter()
            .map(|kid| self.kept_of(arena, kid.node, axis, unit))
            .collect();
        let costs: Vec<f64> = kids
            .iter()
            .enumerate()
            .map(|(i, kid)| {
                if held[i].is_none() {
                    self.cost_of(arena, kid.node, axis, unit)
                } else {
                    0.0
                }
            })
            .collect();
        let leaf: Vec<bool> = kids
            .iter()
            .enumerate()
            .map(|(i, kid)| {
                held[i].is_some() && matches!(arena.get(kid.node), Item::Card(card) if card.fixed)
            })
            .collect();
        let fixed_asked: f64 = (0..n)
            .filter(|&i| leaf[i])
            .filter_map(|i| held[i])
            .map(|k| k.px)
            .sum();
        let asked: f64 = (0..n)
            .filter(|&i| !leaf[i])
            .filter_map(|i| held[i])
            .map(|k| k.px)
            .sum();
        let mut free = room
            - (n as f64 - 1.0) * unit[ix(axis)]
            - held
                .iter()
                .map(|kept| kept.map_or(0.0, |k| k.cost))
                .sum::<f64>();
        if free < -EPS {
            return None;
        }
        let sharing_any = held.iter().any(Option::is_none);
        let cost_sum: f64 = costs.iter().sum();
        let min = self.min_on(axis);
        let mut fixed_scale = 1.0;
        if fixed_asked > 0.0 {
            let need = min.max(cost_sum);
            if !sharing_any && asked == 0.0 {
                fixed_scale = free.max(0.0) / fixed_asked;
            } else if free - fixed_asked < need {
                fixed_scale = (free - need.min(free.max(0.0))).max(0.0) / fixed_asked;
            }
        }
        free -= fixed_asked * fixed_scale;
        let mut scale = 1.0;
        if asked > 0.0 && !sharing_any {
            scale = free.max(0.0) / asked;
        }
        if asked > 0.0 && sharing_any {
            if free - asked < min {
                scale = (free - min.min(free.max(0.0))).max(0.0) / asked;
            }
            if free - asked * scale < cost_sum {
                scale = (free - cost_sum).max(0.0) / asked;
            }
        }
        let mut rest = free - asked * scale;
        let mut sizes: Vec<f64> = (0..n)
            .map(|i| match held[i] {
                Some(kept) => kept.px * if leaf[i] { fixed_scale } else { scale } + kept.cost,
                None => 0.0,
            })
            .collect();
        let mut open: Vec<usize> = (0..n).filter(|&i| held[i].is_none()).collect();
        if rest < cost_sum - EPS {
            return None;
        }
        let frames: Vec<f64> = kids
            .iter()
            .map(|kid| self.frame_of(arena, kid.node, axis, unit))
            .collect();
        loop {
            let shared: f64 = open.iter().map(|&i| kids[i].share).sum();
            let left = rest - open.iter().map(|&i| frames[i]).sum::<f64>();
            let of = |i: usize| {
                frames[i]
                    + if shared > 0.0 {
                        (kids[i].share / shared) * left.max(0.0)
                    } else {
                        0.0
                    }
            };
            let mut clamped = false;
            let mut keep = Vec::new();
            for &i in &open {
                if of(i) < costs[i] - EPS {
                    sizes[i] = costs[i];
                    rest -= costs[i];
                    clamped = true;
                } else {
                    keep.push(i);
                }
            }
            if clamped {
                open = keep;
                continue;
            }
            for &i in &open {
                sizes[i] = of(i);
            }
            if unit[ix(axis)] == 0.0 && sizes.iter().any(|&size| size <= EPS * room.max(1.0)) {
                return None;
            }
            return Some(sizes);
        }
    }

    /// Places every node of the tree at the px of its slot, and derives the lines, the cells, the frames and the
    /// heads. Returns for each axis whether a cut could not hold its corridors.
    fn lay(&mut self, unit: [f64; 2], sized: bool) -> [bool; 2] {
        let mut crowded = [false, false];
        let extent_of = if sized { [self.w, self.h] } else { [1.0, 1.0] };
        let mut order: Vec<NodeId> = Vec::new();
        let mut spots: HashMap<NodeId, Extent> = HashMap::new();
        let mut insets: HashMap<NodeId, Extent> = HashMap::new();
        let mut up: HashMap<NodeId, (NodeId, Option<usize>)> = HashMap::new();
        let mut leaves: Vec<NodeId> = Vec::new();
        let mut boxes: HashMap<String, NodeId> = HashMap::new();
        let mut paths: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        let mut stack: Vec<(NodeId, Extent, Extent, Vec<NodeId>)> = vec![(
            self.root,
            Extent {
                x0: 0.0,
                x1: extent_of[0],
                y0: 0.0,
                y1: extent_of[1],
            },
            Extent::default(),
            Vec::new(),
        )];
        while let Some((node, slot, inset, path)) = stack.pop() {
            order.push(node);
            spots.insert(node, slot);
            insets.insert(node, inset);
            match self.arena.get(node).clone() {
                Item::Cut { axis, kids } => {
                    let u = unit[ix(axis)];
                    let from = slot.lo(axis) + inset.lo(axis);
                    let room = slot.hi(axis) - inset.hi(axis) - from;
                    let sizes = if sized {
                        self.kid_sizes(node, room, unit)
                    } else {
                        Some(kids.iter().map(|kid| kid.share * room).collect())
                    };
                    if sizes.is_none() {
                        crowded[ix(axis)] = true;
                    }
                    // default: a crowded cut that keeps no sizes shares the whole slot by the fractions of its kids.
                    let each = sizes.clone().unwrap_or_else(|| {
                        kids.iter()
                            .map(|kid| kid.share * room.max(slot.hi(axis) - slot.lo(axis)))
                            .collect()
                    });
                    let mut at = if sizes.is_some() { from } else { slot.lo(axis) };
                    let mut start = slot.lo(axis);
                    let mut placed = Vec::new();
                    for (i, kid) in kids.iter().enumerate() {
                        up.insert(kid.node, (node, Some(i)));
                        let size = each[i];
                        let last = i == kids.len() - 1;
                        let end = if last {
                            slot.hi(axis)
                        } else if sizes.is_some() {
                            at + size + u / 2.0
                        } else {
                            at + size
                        };
                        let kid_inset = inset.with(
                            axis,
                            if i == 0 { inset.lo(axis) } else { u / 2.0 },
                            if last { inset.hi(axis) } else { u / 2.0 },
                        );
                        placed.push((
                            kid.node,
                            slot.with(axis, start, end),
                            kid_inset,
                            path.clone(),
                        ));
                        at += if sizes.is_some() { size + u } else { size };
                        start = end;
                    }
                    // The stack takes the kids in reverse, so they are placed in the order of the tree.
                    stack.extend(placed.into_iter().rev());
                }
                Item::Box { id, inner, .. } => {
                    boxes.insert(id.clone(), node);
                    paths.insert(node, path.clone());
                    up.insert(inner, (node, None));
                    let head = if sized { self.head_of(&id) } else { 0.0 };
                    let frame = self.frame_in(unit);
                    let mut within = path;
                    within.push(node);
                    stack.push((
                        inner,
                        slot,
                        Extent {
                            x0: inset.x0 + frame[0],
                            x1: inset.x1 + frame[0],
                            y0: inset.y0 + head,
                            y1: inset.y1 + frame[1],
                        },
                        within,
                    ));
                }
                Item::Card(_) => {
                    leaves.push(node);
                    paths.insert(node, path);
                }
            }
        }
        let px_of = spots.clone();
        let mut xv = Vec::new();
        let mut yv = Vec::new();
        for node in &order {
            let e = px_of[node];
            let unit_slot = Extent {
                x0: e.x0 / extent_of[0],
                x1: e.x1 / extent_of[0],
                y0: e.y0 / extent_of[1],
                y1: e.y1 / extent_of[1],
            };
            spots.insert(*node, unit_slot);
            if matches!(self.arena.get(*node), Item::Card(_)) {
                xv.extend([unit_slot.x0, unit_slot.x1]);
                yv.extend([unit_slot.y0, unit_slot.y1]);
            }
        }
        self.xs = lines_of(xv);
        self.ys = lines_of(yv);
        let mut at: [Vec<f64>; 2] = [
            self.xs.iter().map(|f| f * extent_of[0]).collect(),
            self.ys.iter().map(|f| f * extent_of[1]).collect(),
        ];
        for node in &order {
            if !matches!(self.arena.get(*node), Item::Card(_)) {
                continue;
            }
            let e = px_of[node];
            let u = spots[node];
            at[0][line_of(&self.xs, u.x0)] = e.x0;
            at[0][line_of(&self.xs, u.x1)] = e.x1;
            at[1][line_of(&self.ys, u.y0)] = e.y0;
            at[1][line_of(&self.ys, u.y1)] = e.y1;
        }
        self.lines_at = if sized { Some(at) } else { None };
        self.at = order
            .iter()
            .map(|node| {
                let e = spots[node];
                (
                    *node,
                    [
                        line_of(&self.xs, e.x0),
                        line_of(&self.xs, e.x1),
                        line_of(&self.ys, e.y0),
                        line_of(&self.ys, e.y1),
                    ],
                )
            })
            .collect();
        self.spots = spots;
        self.insets = insets;
        self.up = up;
        self.leaves = HashMap::new();
        self.by_id = HashMap::new();
        self.list = Vec::new();
        for &leaf in &leaves {
            let Item::Card(card) = self.arena.get(leaf) else {
                continue;
            };
            let [c0, c1, r0, r1] = self.at[&leaf];
            self.leaves.insert(card.id.clone(), leaf);
            self.by_id.insert(card.id.clone(), self.list.len());
            self.list.push(Cell {
                id: card.id.clone(),
                c0,
                c1,
                r0,
                r1,
                fixed: card.fixed,
                data: card.data.clone(),
                width: card.width,
                height: card.height,
            });
        }
        let mut frames = HashMap::new();
        let mut above = HashMap::new();
        for &leaf in &leaves {
            let Item::Card(card) = self.arena.get(leaf) else {
                continue;
            };
            let [c0, c1, r0, r1] = self.at[&leaf];
            let mut counts = Frames::default();
            let mut heads = 0.0;
            for outer in &paths[&leaf] {
                let [b0, b1, s0, s1] = self.at[outer];
                if b0 == c0 {
                    counts.left += 1.0;
                }
                if b1 == c1 {
                    counts.right += 1.0;
                }
                if s1 == r1 {
                    counts.bottom += 1.0;
                }
                if s0 == r0 && sized {
                    heads += self.head_of(box_id(&self.arena, *outer));
                }
            }
            if !self.frames_none && (counts.left > 0.0 || counts.right > 0.0 || counts.bottom > 0.0)
            {
                frames.insert(card.id.clone(), counts);
            }
            above.insert(card.id.clone(), heads);
        }
        for (id, &node) in &boxes {
            let r0 = self.at[&node][2];
            let mut heads = 0.0;
            for outer in &paths[&node] {
                if self.at[outer][2] == r0 && sized {
                    heads += self.head_of(box_id(&self.arena, *outer));
                }
            }
            above.insert(id.clone(), heads);
        }
        self.boxes = boxes;
        self.card_frames = frames;
        self.above = above;
        crowded
    }

    /// Writes the attributes of every card back into the tree, and lays the tree again.
    fn commit(&mut self) {
        for card in &self.list {
            let leaf = self.leaves[&card.id];
            if let Item::Card(node) = self.arena.get_mut(leaf) {
                node.fixed = card.fixed;
                node.data = card.data.clone();
                node.width = card.width;
                node.height = card.height;
            }
        }
        self.derive();
    }

    /// The lines on an axis at which the rectangle of a node starts and ends.
    fn on(&self, node: NodeId, axis: Axis) -> (usize, usize) {
        let [c0, c1, r0, r1] = self.at[&node];
        match axis {
            Axis::X => (c0, c1),
            Axis::Y => (r0, r1),
        }
    }

    /// Puts `next` where `node` stands: in its cut, inside its box, or as the root.
    fn put(&mut self, node: NodeId, next: NodeId) {
        let Some(&(holder, at)) = self.up.get(&node) else {
            self.root = next;
            return;
        };
        let Some(at) = at else {
            if let Item::Box { inner, .. } = self.arena.get_mut(holder) {
                *inner = next;
            }
            return;
        };
        let axis = self.arena.axis(holder);
        if let Item::Cut { axis: inner, kids } = self.arena.get(next).clone()
            && inner == axis
        {
            let share = self.arena.kids(holder)[at].share;
            let spliced: Vec<Kid> = kids
                .iter()
                .map(|kid| Kid {
                    share: share * kid.share,
                    node: kid.node,
                })
                .collect();
            self.arena.kids_mut(holder).splice(at..at + 1, spliced);
            return;
        }
        self.arena.kids_mut(holder)[at].node = next;
    }

    /// The node that leaves with the card `leaf`: the card, or the box around it that holds nothing else.
    fn departing(&self, leaf: NodeId) -> NodeId {
        let mut node = leaf;
        while let Some(&(holder, None)) = self.up.get(&node) {
            node = holder;
        }
        node
    }

    /// Whether an id names a card or a box of the tree.
    pub fn taken(&self, id: &str) -> bool {
        self.by_id.contains_key(id) || self.boxes.contains_key(id)
    }

    /// Whether `id` names a box of the tree.
    pub fn is_box(&self, id: &str) -> bool {
        self.boxes.contains_key(id)
    }

    /// Sets the px that the host draws inside the top of each box above its inner node. An id that is no box and a
    /// head that is no finite number from zero are refused, and nothing changes.
    pub fn set_heads(&mut self, heads: &serde_json::Map<String, Value>) -> Result<(), String> {
        let mut next = HashMap::new();
        for (id, px) in heads {
            if !self.boxes.contains_key(id) {
                return Err(format!(
                    "soksak: heads name {}, which is no box",
                    json_text(&Value::String(id.clone()))
                ));
            }
            match px.as_f64() {
                Some(px) if px.is_finite() && px >= 0.0 => {
                    next.insert(id.clone(), px);
                }
                _ => {
                    return Err(format!(
                        "soksak: the head of {} is {}",
                        json_text(&Value::String(id.clone())),
                        plain_text(px)
                    ));
                }
            }
        }
        self.heads = next;
        self.derive();
        Ok(())
    }

    // ---- the plane ------------------------------------------------------------------------------------------

    /// Sets the size of the plane; a width or a height that is no finite number from zero is refused and changes
    /// nothing. The fractions stay.
    pub fn resize(&mut self, width: f64, height: f64) -> Result<(), String> {
        measure("width", width)?;
        measure("height", height)?;
        self.w = width;
        self.h = height;
        if !self.list.is_empty() {
            self.derive();
        }
        Ok(())
    }

    pub fn width(&self) -> f64 {
        self.w
    }

    pub fn height(&self) -> f64 {
        self.h
    }

    /// Every card of the grid in the order of the tree.
    pub fn cards(&self) -> &[Cell] {
        &self.list
    }

    pub fn card(&self, id: &str) -> Option<&Cell> {
        self.by_id.get(id).map(|&i| &self.list[i])
    }

    /// Replaces the payload of a card or a box.
    pub fn set_data(&mut self, id: &str, data: Value) -> bool {
        if let Some(&node) = self.boxes.get(id) {
            if let Item::Box { data: held, .. } = self.arena.get_mut(node) {
                *held = Some(data);
            }
            return true;
        }
        let Some(&i) = self.by_id.get(id) else {
            return false;
        };
        self.list[i].data = Some(data.clone());
        if let Item::Card(card) = self.arena.get_mut(self.leaves[id]) {
            card.data = Some(data);
        }
        true
    }

    /// Sets whether the layout may split, close or move a card.
    pub fn set_fixed(&mut self, id: &str, fixed: bool) -> bool {
        let Some(&i) = self.by_id.get(id) else {
            return false;
        };
        self.list[i].fixed = fixed;
        if let Item::Card(card) = self.arena.get_mut(self.leaves[id]) {
            card.fixed = fixed;
        }
        true
    }

    /// Sets the px size of a card on an axis, or removes it with `None`. A size that is no finite number from zero is
    /// refused with false.
    pub fn set_size(&mut self, id: &str, axis: Option<Axis>, px: Option<f64>) -> bool {
        let Some(axis) = axis else { return false };
        let Some(&i) = self.by_id.get(id) else {
            return false;
        };
        let px = match px.map(Finite::try_from) {
            Some(Ok(px)) if px.get() >= 0.0 => Some(px),
            Some(_) => return false,
            None => None,
        };
        match axis {
            Axis::X => self.list[i].width = px,
            Axis::Y => self.list[i].height = px,
        }
        self.commit();
        true
    }

    /// The lines of an axis, as fractions of the plane.
    pub fn lines(&self, axis: Axis) -> Vec<f64> {
        match axis {
            Axis::X => self.xs.clone(),
            Axis::Y => self.ys.clone(),
        }
    }

    /// The state: the slicing tree.
    pub fn to_node(&self) -> Node {
        self.arena.to_node(self.root)
    }

    /// The stored form `{root}`; refuses a share that JSON cannot carry with its path, such as `root.kids[0].share`.
    pub fn to_json(&self) -> Result<Value, String> {
        let root = self.to_node().to_json().map_err(|error| format!("root.{error}"))?;
        Ok(json!({"root": root}))
    }

    /// Replaces the arrangement while keeping the plane and the options; a state that is no canonical tree is refused.
    pub fn replace(&mut self, state: &Value) -> Result<(), String> {
        let root = read_state(state)?;
        self.load(&root);
        self.commit();
        Ok(())
    }

    fn plane(&self) -> Plane<'_> {
        let sized = self.w > 0.0 && self.h > 0.0;
        Plane {
            xs: &self.xs,
            ys: &self.ys,
            cards: &self.list,
            width: self.w,
            height: self.h,
            gap: self.gap,
            min_width: self.min_w,
            min_height: self.min_h,
            frames: &self.card_frames,
            unit: if sized { Some(self.unit) } else { None },
            at: self.lines_at.as_ref(),
        }
    }

    fn arr(&self, axis: Axis) -> &[f64] {
        match axis {
            Axis::X => &self.xs,
            Axis::Y => &self.ys,
        }
    }

    fn size(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.w,
            Axis::Y => self.h,
        }
    }

    // ---- reading the arrangement ----------------------------------------------------------------------------

    /// The drawn rectangle of the card or the box `id`: a box between its lines, each inset by its corridor and by
    /// the frames around it, with the heads of the boxes around it that start on its top line inside its top.
    pub fn rect(&self, id: &str) -> Option<Rect> {
        if let Some(card) = self.card(id) {
            return Some(geometry::rect_in(&geometry::frame_of(&self.plane()), card));
        }
        let &node = self.boxes.get(id)?;
        let [c0, c1, r0, r1] = self.at[&node];
        let inset = self.insets[&node];
        let x = self.boundary_pos(Axis::X, c0 as f64) + inset.x0;
        let y = self.boundary_pos(Axis::Y, r0 as f64) + inset.y0 - self.above[id];
        Some(Rect {
            x,
            y,
            w: (self.boundary_pos(Axis::X, c1 as f64) - inset.x1 - x).max(0.0),
            h: (self.boundary_pos(Axis::Y, r1 as f64) - inset.y1 - y).max(0.0),
        })
    }

    /// The px of the heads of the boxes around the card or the box `id` that are drawn inside the top of its
    /// rectangle.
    pub fn heads_above(&self, id: &str) -> Result<f64, String> {
        self.above.get(id).copied().ok_or_else(|| {
            format!(
                "soksak: {} is no card or box of the grid",
                json_text(&Value::String(id.to_string()))
            )
        })
    }

    /// The rectangle of every card in the order of the tree.
    pub fn rects(&self) -> Vec<(String, Rect)> {
        let plane = self.plane();
        let frame = geometry::frame_of(&plane);
        self.list
            .iter()
            .map(|card| (card.id.clone(), geometry::rect_in(&frame, card)))
            .collect()
    }

    fn rect_map(&self) -> HashMap<String, Rect> {
        self.rects().into_iter().collect()
    }

    /// Where a drop at the point lands.
    pub fn zone_at(&self, x: f64, y: f64, options: &Value) -> Result<Option<Value>, String> {
        geometry::zone_at(&self.plane(), x, y, options)
    }

    /// The cards that span across a line.
    pub fn cards_crossing(&self, axis: Axis, line: usize) -> Vec<Cell> {
        geometry::crossing(&self.plane(), axis, line)
            .into_iter()
            .cloned()
            .collect()
    }

    /// rules returns the rules of the plane as a reader receives them, or the refusal of a number JSON cannot carry with its path.
    pub fn rules(&self) -> Result<Vec<Value>, String> {
        geometry::rules(&self.plane())
    }

    /// rule_list returns the rules of the plane to draw, each with its rectangle in plane points.
    pub fn rule_list(&self) -> Vec<geometry::Rule> {
        geometry::rule_list(&self.plane())
    }

    pub fn dividers(&self) -> Result<Vec<Value>, String> {
        geometry::dividers(&self.plane(), self.grab)
    }

    // ---- boundaries -----------------------------------------------------------------------------------------

    /// Draws `node`, which keeps a px size on `axis`, `delta` px larger at its start or end edge.
    fn grow(&mut self, node: NodeId, axis: Axis, delta: f64, end: bool) {
        match self.arena.get(node).clone() {
            Item::Box { inner, .. } => self.grow(inner, axis, delta, end),
            Item::Cut { axis: along, kids } => {
                let chosen: Vec<Kid> = if along == axis {
                    vec![if end {
                        kids[kids.len() - 1].clone()
                    } else {
                        kids[0].clone()
                    }]
                } else {
                    kids
                };
                for kid in chosen {
                    if self
                        .held_of(&self.arena, kid.node, axis, self.unit)
                        .is_some()
                    {
                        self.grow(kid.node, axis, delta, end);
                    }
                }
            }
            Item::Card(card) => {
                let i = self.by_id[&card.id];
                let Some(own) = self.list[i].size(axis) else {
                    return;
                };
                let now = self.content(&self.arena, node, axis);
                let size = if now > EPS {
                    if (now - own).abs() < 1e-6 {
                        own + delta
                    } else {
                        own * (now + delta) / now
                    }
                } else {
                    own + delta
                };
                self.list[i].width = if axis == Axis::X {
                    Some(size.max(0.0))
                } else {
                    self.list[i].width
                };
                self.list[i].height = if axis == Axis::Y {
                    Some(size.max(0.0))
                } else {
                    self.list[i].height
                };
            }
        }
    }

    /// Where a boundary is now, in px along its axis; 0 for a line that is no line of the axis.
    pub fn boundary_pos(&self, axis: Axis, line: f64) -> f64 {
        if line.fract() != 0.0 || !line.is_finite() {
            return 0.0;
        }
        let along = geometry::line_positions(&self.plane(), axis);
        if line >= 0.0 && (line as usize) < along.len() {
            along[line as usize]
        } else {
            0.0
        }
    }

    /// Whether `line` is an interior line of the axis.
    pub fn has_boundary(&self, axis: Axis, line: f64) -> bool {
        line.is_finite()
            && line.fract() == 0.0
            && line >= 1.0
            && line <= self.arr(axis).len() as f64 - 2.0
    }

    /// The px range a boundary may move within while every card keeps its minimum.
    pub fn boundary_range(&self, axis: Axis, line: f64) -> [f64; 2] {
        if !self.has_boundary(axis, line) {
            return [0.0, 0.0];
        }
        let line = line as usize;
        let plane = self.plane();
        if !geometry::holds_sizes(&plane, axis) {
            let declared = geometry::held_sizes(&plane, axis);
            if declared[line - 1].is_some() != declared[line].is_some() {
                let at = self.boundary_pos(axis, line as f64);
                return [at, at];
            }
        }
        let now = self.rect_map();
        let at = self.boundary_pos(axis, line as f64);
        let mut toward = f64::INFINITY;
        let mut away = f64::INFINITY;
        for (cut, i) in self.seams(axis, line) {
            let kids = self.arena.kids(cut);
            toward = toward.min(self.loses(&now, kids[i].node, axis));
            away = away.min(self.loses(&now, kids[i + 1].node, axis));
        }
        if toward == f64::INFINITY {
            return [at, at];
        }
        [at - toward, at + away]
    }

    /// What a node can lose on an axis before a card inside it is drawn below its minimum.
    fn loses(&self, now: &HashMap<String, Rect>, node: NodeId, axis: Axis) -> f64 {
        let drawn = |node: NodeId| {
            let e = self.extent_of(now, node);
            e.hi(axis) - e.lo(axis)
        };
        match self.arena.get(node) {
            Item::Box { inner, .. } => self.loses(now, *inner, axis),
            Item::Card(card) => (drawn(node)
                - self.min_on(axis)
                - if axis == Axis::Y {
                    self.above[&card.id]
                } else {
                    0.0
                })
            .max(0.0),
            Item::Cut { .. } if self.held_of(&self.arena, node, axis, self.unit).is_some() => {
                (drawn(node) - self.need(now, now, node, axis)).max(0.0)
            }
            Item::Cut { axis: along, kids } => {
                if *along != axis {
                    return kids
                        .iter()
                        .map(|kid| self.loses(now, kid.node, axis))
                        .fold(f64::INFINITY, f64::min);
                }
                let open: Vec<NodeId> = kids
                    .iter()
                    .map(|kid| kid.node)
                    .filter(|&kid| self.held_of(&self.arena, kid, axis, self.unit).is_none())
                    .collect();
                let total: f64 = open
                    .iter()
                    .map(|&kid| self.content(&self.arena, kid, axis))
                    .sum();
                let mut most = f64::INFINITY;
                for &kid in &open {
                    let part = self.content(&self.arena, kid, axis);
                    if part > EPS {
                        most = most.min(self.loses(now, kid, axis) * total / part);
                    }
                }
                if most == f64::INFINITY { 0.0 } else { most }
            }
        }
    }

    /// The seams of the cuts along `axis` that stand on the line: each cut and the index of the kid before it.
    fn seams(&self, axis: Axis, line: usize) -> Vec<(NodeId, usize)> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(node) = stack.pop() {
            match self.arena.get(node) {
                Item::Box { inner, .. } => stack.push(*inner),
                Item::Card(_) => {}
                Item::Cut { axis: along, kids } => {
                    if *along == axis {
                        for (i, kid) in kids.iter().enumerate().take(kids.len() - 1) {
                            if self.on(kid.node, axis).1 == line {
                                out.push((node, i));
                            }
                        }
                    }
                    stack.extend(kids.iter().rev().map(|kid| kid.node));
                }
            }
        }
        out
    }

    /// Moves a boundary to a position in px and returns the position it arrived at.
    pub fn move_boundary(&mut self, axis: Axis, line: f64, px: f64, allow_snap: bool) -> f64 {
        if !self.has_boundary(axis, line) || !px.is_finite() {
            return self.boundary_pos(axis, line);
        }
        let index = line as usize;
        let [min, max] = self.boundary_range(axis, line);
        let mut target = px.max(min).min(max);
        if allow_snap && self.snap_merge {
            let along = geometry::line_positions(&self.plane(), axis);
            for edge in [along[index - 1], along[index + 1]] {
                if edge >= min - EPS && edge <= max + EPS && (target - edge).abs() < self.snap_at {
                    target = edge;
                }
            }
        }
        if (target - self.boundary_pos(axis, line)).abs() < 1e-9 {
            return self.boundary_pos(axis, line);
        }
        let off = target - self.boundary_pos(axis, line);
        let seams = self.seams(axis, index);
        let kept = self.to_node();
        let contents: Vec<Vec<f64>> = seams
            .iter()
            .map(|&(cut, _)| {
                self.arena
                    .kids(cut)
                    .iter()
                    .map(|kid| self.content(&self.arena, kid.node, axis))
                    .collect()
            })
            .collect();
        let held: Vec<Vec<bool>> = seams
            .iter()
            .map(|&(cut, _)| {
                self.arena
                    .kids(cut)
                    .iter()
                    .map(|kid| {
                        self.held_of(&self.arena, kid.node, axis, self.unit)
                            .is_some()
                    })
                    .collect()
            })
            .collect();
        for (k, &(cut, i)) in seams.iter().enumerate() {
            let before = self.arena.kids(cut)[i].node;
            let after = self.arena.kids(cut)[i + 1].node;
            if held[k][i] {
                self.grow(before, axis, off, true);
            }
            if held[k][i + 1] {
                self.grow(after, axis, -off, false);
            }
            let mut want = contents[k].clone();
            want[i] += off;
            want[i + 1] -= off;
            let open: Vec<usize> = (0..want.len()).filter(|&n| !held[k][n]).collect();
            let shared: f64 = open.iter().map(|&n| self.arena.kids(cut)[n].share).sum();
            let pool: f64 = open.iter().map(|&n| want[n].max(0.0)).sum();
            if pool <= EPS {
                continue;
            }
            for &n in &open {
                self.arena.kids_mut(cut)[n].share = (want[n].max(0.0) / pool) * shared;
            }
        }
        self.commit();
        if !self.has_area(&HashSet::new()) {
            self.load(&kept);
            return self.boundary_pos(axis, line);
        }
        match seams.first() {
            Some(&(cut, i)) => {
                let node = self.arena.kids(cut)[i].node;
                self.boundary_pos(axis, self.on(node, axis).1 as f64)
            }
            None => self.boundary_pos(axis, line),
        }
    }

    /// Moves a boundary so the two cards beside it are drawn at the same size.
    pub fn center_boundary(&mut self, axis: Axis, line: f64) -> f64 {
        if !self.has_boundary(axis, line) {
            return self.boundary_pos(axis, line);
        }
        let middle = self.middle_of(axis, line as usize);
        self.move_boundary(axis, line, middle, false)
    }

    /// Where the two innermost cards meeting at a boundary come out the same size.
    fn middle_of(&self, axis: Axis, line: usize) -> f64 {
        let plane = self.plane();
        let along = geometry::line_positions(&plane, axis);
        let seen = geometry::lines_read(&plane, axis);
        let mut start = f64::NEG_INFINITY;
        let mut end = f64::INFINITY;
        let mut ins_start = 0.0;
        let mut ins_end = 0.0;
        for card in &self.list {
            if card.hi(axis) == line && along[card.lo(axis)] > start {
                start = along[card.lo(axis)];
                ins_start = geometry::card_inset(&plane, axis, card, End::Lo, &seen);
            }
            if card.lo(axis) == line && along[card.hi(axis)] < end {
                end = along[card.hi(axis)];
                ins_end = geometry::card_inset(&plane, axis, card, End::Hi, &seen);
            }
        }
        if start == f64::NEG_INFINITY {
            start = along[line - 1];
            ins_start = geometry::inset(&plane, axis, line - 1, End::Lo, &seen);
        }
        if end == f64::INFINITY {
            end = along[line + 1];
            ins_end = geometry::inset(&plane, axis, line + 1, End::Hi, &seen);
        }
        (start + end) / 2.0 + (ins_start - ins_end) / 2.0
    }

    /// Replaces the arrangement with an equal grid of the cards in reading order
    /// ([even arrangement](../../../../packages/soksak/docs/layout.md#even-arrangement)). The empty card that it adds
    /// takes the `id` of `init`, which no card of the layout holds, or an id that the grid issues. Returns false and
    /// changes nothing when no grid keeps every cell at least the minimum.
    pub fn arrange(&mut self, mode: &Value, init: &Value) -> Result<bool, String> {
        if mode.as_str() != Some("even") {
            return Err(format!("unknown arrangement \"{}\"", plain_text(mode)));
        }
        let wanted = init.get("id").and_then(Value::as_str);
        if let Some(wanted) = wanted
            && self.taken(wanted)
        {
            return Err(format!("card {wanted} is a member of the layout"));
        }
        let n = self.list.len();
        if n == 0 {
            return Ok(false);
        }
        let cell =
            |count: usize, size: f64| (size - (count as f64 - 1.0) * self.gap) / count as f64;
        let mut best: Option<(usize, usize, usize, f64)> = None;
        for rows in 1..=n + 1 {
            let columns = n.div_ceil(rows);
            let empty = rows * columns - n;
            if empty > 1 {
                continue;
            }
            let cell_w = cell(columns, self.w);
            let cell_h = cell(rows, self.h);
            if cell_w < self.min_w || cell_h < self.min_h {
                continue;
            }
            let skew = (cell_w / cell_h).ln().abs();
            let better = match best {
                None => true,
                Some((_, _, best_empty, best_skew)) => {
                    skew < best_skew - 1e-9
                        || ((skew - best_skew).abs() <= 1e-9 && empty < best_empty)
                }
            };
            if better {
                best = Some((rows, columns, empty, skew));
            }
        }
        let Some((rows, columns, empty, _)) = best else {
            return Ok(false);
        };
        let cut_of = |axis: Axis, mut kids: Vec<Node>| {
            if kids.len() == 1 {
                return kids.remove(0);
            }
            let share = 1.0 / kids.len() as f64;
            Node::Cut {
                axis,
                kids: kids.into_iter().map(|kid| (share, kid)).collect(),
            }
        };
        let mut reading: Vec<&Cell> = self.list.iter().collect();
        reading.sort_by(|p, q| p.r0.cmp(&q.r0).then(p.c0.cmp(&q.c0)));
        let mut cards: Vec<Node> = reading
            .iter()
            .map(|card| {
                let Item::Card(leaf) = self.arena.get(self.leaves[&card.id]) else {
                    unreachable!()
                };
                let mut leaf = leaf.clone();
                leaf.width = None;
                leaf.height = None;
                Node::Card(leaf)
            })
            .collect();
        for _ in 0..empty {
            let id = match wanted {
                Some(wanted) => wanted.to_string(),
                None => self.next_id(),
            };
            cards.push(Node::Card(Card {
                id,
                data: None,
                fixed: false,
                width: None,
                height: None,
            }));
        }
        let mut column_nodes = Vec::new();
        for c in 0..columns {
            let column: Vec<Node> = (0..rows).map(|r| cards[r * columns + c].clone()).collect();
            column_nodes.push(cut_of(Axis::Y, column));
        }
        let root = cut_of(Axis::X, column_nodes);
        self.load(&root);
        self.commit();
        Ok(true)
    }

    /// ADD ([add and remove](../../../../packages/soksak/docs/layout.md#add-and-remove)): adds `node` beside
    /// `target` toward `side` and returns its id. A refusal, a result below a minimum included, changes nothing.
    pub fn insert(&mut self, target: &[String], side: &str, node: &Node) -> Result<String, String> {
        self.by_cuts(|arena, root, grid| cuts::insert_node(arena, root, grid, target, side, node))?;
        Ok(match node {
            Node::Box { id, .. } => id.clone(),
            Node::Card(card) => card.id.clone(),
            Node::Cut { .. } => String::new(),
        })
    }

    /// Whether `target` and `side` name the vacated slot of the node `id`.
    pub fn vacates(&self, id: &str, target: &[String], side: &str) -> bool {
        cuts::vacates_node(&self.arena, self.root, id, target, side)
    }

    /// The vacated slot of the node `id` as a target and a side.
    pub fn vacated_slot(&self, id: &str) -> (Vec<String>, &'static str) {
        cuts::vacated_slot_of(&self.arena, self.root, id)
    }

    /// EXCHANGE: puts the node `a` where the node `b` stands and `b` where `a` stood.
    pub fn exchange(&mut self, a: &str, b: &str) -> Result<(), String> {
        self.by_cuts(|arena, root, grid| cuts::exchange_nodes(arena, root, grid, a, b))
    }

    /// REMOVE: takes the node `id` out of its cut and returns the node that left.
    pub fn withdraw(&mut self, id: &str) -> Result<Node, String> {
        let mut left = None;
        self.by_cuts(|arena, root, grid| {
            let cards: Vec<(String, bool)> = grid
                .list
                .iter()
                .map(|card| (card.id.clone(), card.fixed))
                .collect();
            let (root, node) = cuts::withdraw_node(arena, root, id, &cards, grid)?;
            left = Some(arena.to_node(node));
            Ok(root)
        })?;
        left.ok_or_else(|| format!("card {id} is not a member of the layout"))
    }

    /// The group split of the card or box `target`: the box `box_id` with `data` and a head of `head` px takes the
    /// place of `target`, around a cut of two halves that holds `target` and `node` toward `side`, judged once.
    pub fn group(
        &mut self,
        target: &str,
        side: &str,
        node: &Node,
        box_id: &str,
        data: Option<Value>,
        head: f64,
    ) -> Result<(), String> {
        if matches!(node, Node::Cut { .. }) {
            return Err("soksak: a group takes a card or a box node".into());
        }
        if box_id.is_empty() {
            return Err("soksak: a group names no box".into());
        }
        if !head.is_finite() || head < 0.0 {
            return Err(format!(
                "soksak: the head of {} is {}",
                json_text(&Value::String(box_id.to_string())),
                text(head)
            ));
        }
        let heads = self.heads.clone();
        self.heads.insert(box_id.to_string(), head);
        let made = self.by_cuts(|arena, root, grid| {
            cuts::group_node(arena, root, grid, target, side, node, box_id, data)
        });
        if made.is_err() {
            self.heads = heads;
            self.derive();
        }
        made
    }

    /// The wrap of the card or box `target`: the box `box_id` with `data` and a head of `head` px takes the place of
    /// `target`, with its fraction, around `target` alone, judged once
    /// ([add and remove](../../../../packages/soksak/docs/layout.md#add-and-remove)).
    pub fn wrap(
        &mut self,
        target: &str,
        box_id: &str,
        data: Option<Value>,
        head: f64,
    ) -> Result<(), String> {
        if box_id.is_empty() {
            return Err("soksak: a wrap names no box".into());
        }
        if !head.is_finite() || head < 0.0 {
            return Err(format!(
                "soksak: the head of {} is {}",
                json_text(&Value::String(box_id.to_string())),
                text(head)
            ));
        }
        let heads = self.heads.clone();
        self.heads.insert(box_id.to_string(), head);
        let made = self
            .by_cuts(|arena, root, grid| cuts::wrap_node(arena, root, grid, target, box_id, data));
        if made.is_err() {
            self.heads = heads;
            self.derive();
        }
        made
    }

    /// Takes the box `id` out of the tree: its inner node takes its place, and its head leaves with it.
    pub fn unwrap(&mut self, id: &str) -> Result<(), String> {
        if !self.boxes.contains_key(id) {
            if self.leaves.contains_key(id) {
                return Err(format!("card {id} is no box"));
            }
            return Err(format!("card {id} is not a member of the layout"));
        }
        let heads = self.heads.clone();
        self.heads.remove(id);
        let made = self.by_cuts(|arena, root, grid| Ok(cuts::unwrap_node(arena, root, grid, id)));
        if made.is_err() {
            self.heads = heads;
            self.derive();
        }
        made
    }

    /// WEIGH: the kids of one cut that hold the ids of `weights`, one id each, share the fractions they had in the
    /// ratio of their weights, and every other kid keeps its fraction
    /// ([weights](../../../../packages/soksak/docs/layout.md#weights)).
    pub fn weigh(&mut self, weights: &serde_json::Map<String, Value>) -> Result<(), String> {
        self.by_cuts(|arena, root, grid| cuts::weigh_node(arena, root, grid, weights))
    }

    /// Gives the kids of every cut that take a fraction equal fractions.
    pub fn even(&mut self) -> Result<(), String> {
        self.by_cuts(|arena, root, grid| {
            cuts::even_cuts(arena, root, grid);
            Ok(root)
        })
    }

    /// Keeps each fixed card without a px size on the axis of its cut at the size it had before an operation.
    fn keep_fixed(&mut self, before: &HashMap<String, Rect>) {
        let mut cuts_found = Vec::new();
        let mut stack = vec![self.root];
        while let Some(node) = stack.pop() {
            match self.arena.get(node) {
                Item::Box { inner, .. } => stack.push(*inner),
                Item::Card(_) => {}
                Item::Cut { kids, .. } => {
                    cuts_found.push(node);
                    stack.extend(kids.iter().rev().map(|kid| kid.node));
                }
            }
        }
        let mut changed = false;
        for node in cuts_found {
            let axis = self.arena.axis(node);
            let kids = self.arena.kids(node).clone();
            let sharing: Vec<usize> = (0..kids.len())
                .filter(|&i| {
                    self.held_of(&self.arena, kids[i].node, axis, self.unit)
                        .is_none()
                })
                .collect();
            let fixed: Vec<usize> = sharing
                .iter()
                .copied()
                .filter(|&i| matches!(self.arena.get(kids[i].node), Item::Card(card) if card.fixed && before.contains_key(&card.id)))
                .collect();
            if fixed.is_empty() || fixed.len() >= sharing.len() {
                continue;
            }
            let drawn = |i: usize| self.content(&self.arena, kids[i].node, axis);
            let rest: f64 = sharing.iter().map(|&i| drawn(i)).sum();
            let want: Vec<f64> = fixed
                .iter()
                .map(|&i| {
                    let Item::Card(card) = self.arena.get(kids[i].node) else {
                        unreachable!()
                    };
                    let was = before[&card.id];
                    if axis == Axis::X { was.w } else { was.h }
                })
                .collect();
            let kept: f64 = want.iter().sum();
            let others: f64 = sharing
                .iter()
                .filter(|i| !fixed.contains(i))
                .map(|&i| kids[i].share)
                .sum();
            if rest > kept + EPS
                && others > 0.0
                && fixed
                    .iter()
                    .zip(&want)
                    .any(|(&i, want)| (drawn(i) - want).abs() > 1e-9)
            {
                let total = others * rest / (rest - kept);
                for (&i, want) in fixed.iter().zip(&want) {
                    self.arena.kids_mut(node)[i].share = total * want / rest;
                }
                let sum: f64 = self.arena.kids(node).iter().map(|kid| kid.share).sum();
                for kid in self.arena.kids_mut(node) {
                    kid.share /= sum;
                }
                changed = true;
            }
        }
        if changed {
            self.derive();
            self.commit();
        }
    }

    /// Makes the tree that `make` makes of the tree and lays it. A result that draws a node that it changed below
    /// its minimum is refused with its text, and a refusal puts the arrangement back.
    fn by_cuts(
        &mut self,
        make: impl FnOnce(&mut Arena, NodeId, &Grid) -> Result<NodeId, String>,
    ) -> Result<(), String> {
        let kept = self.to_node();
        let before = self.rect_map();
        let mut arena = std::mem::take(&mut self.arena);
        let made = make(&mut arena, self.root, self);
        self.arena = arena;
        match made {
            Ok(root) => {
                self.root = root;
                self.derive();
                self.commit();
                self.keep_fixed(&before);
                if let Some(below) = self.below_minimum(&before) {
                    self.load(&kept);
                    return Err(below);
                }
                Ok(())
            }
            Err(error) => {
                self.load(&kept);
                Err(error)
            }
        }
    }

    /// The drawn extent of a node: the extent of the drawn rectangles of its cards.
    fn extent_of(&self, now: &HashMap<String, Rect>, node: NodeId) -> Extent {
        let mut e = Extent {
            x0: f64::INFINITY,
            x1: f64::NEG_INFINITY,
            y0: f64::INFINITY,
            y1: f64::NEG_INFINITY,
        };
        for card in self.arena.to_node(node).cards() {
            let r = now[&card.id];
            e.x0 = e.x0.min(r.x);
            e.x1 = e.x1.max(r.x + r.w);
            e.y0 = e.y0.min(r.y);
            e.y1 = e.y1.max(r.y + r.h);
        }
        e
    }

    /// The recursive minimum of a node on an axis ([cuts](../../../../packages/soksak/docs/layout.md#cuts)).
    fn need(
        &self,
        now: &HashMap<String, Rect>,
        before: &HashMap<String, Rect>,
        node: NodeId,
        axis: Axis,
    ) -> f64 {
        let along = |e: Extent| e.hi(axis) - e.lo(axis);
        match self.arena.get(node) {
            Item::Box { inner, .. } => self.need(now, before, *inner, axis),
            Item::Card(card) => {
                let heads = if axis == Axis::Y {
                    self.above[&card.id]
                } else {
                    0.0
                };
                let px = card.size(axis);
                if card.fixed
                    && let Some(px) = px
                {
                    return match before.get(&card.id) {
                        Some(was) => px.min(if axis == Axis::X { was.w } else { was.h }),
                        None => px,
                    };
                }
                if card.fixed {
                    return along(self.extent_of(now, node));
                }
                if let Some(px) = px {
                    return px.min(self.min_on(axis)) + heads;
                }
                self.min_on(axis) + heads
            }
            Item::Cut { axis: cut, kids } => {
                let needs = kids
                    .iter()
                    .map(|kid| self.need(now, before, kid.node, axis));
                if *cut != axis {
                    return needs.fold(f64::NEG_INFINITY, f64::max);
                }
                let corridors = along(self.extent_of(now, node))
                    - kids
                        .iter()
                        .map(|kid| along(self.extent_of(now, kid.node)))
                        .sum::<f64>();
                needs.sum::<f64>() + corridors
            }
        }
    }

    /// The text of the deepest node whose drawn rectangle the last operation changed and that is drawn below its
    /// minimum, or `None`: the first such node in the depth-first order of the tree, a box after the nodes inside it.
    fn below_minimum(&self, before: &HashMap<String, Rect>) -> Option<String> {
        let now = self.rect_map();
        self.below(&now, before, self.root)
    }

    fn moved(
        &self,
        now: &HashMap<String, Rect>,
        before: &HashMap<String, Rect>,
        node: NodeId,
    ) -> bool {
        let differ = |a: f64, b: f64| (a - b).abs() > 1e-6;
        if let Item::Card(card) = self.arena.get(node) {
            let is = now[&card.id];
            return match before.get(&card.id) {
                None => true,
                Some(was) => {
                    differ(was.x, is.x)
                        || differ(was.y, is.y)
                        || differ(was.w, is.w)
                        || differ(was.h, is.h)
                }
            };
        }
        let mut was = Extent {
            x0: f64::INFINITY,
            x1: f64::NEG_INFINITY,
            y0: f64::INFINITY,
            y1: f64::NEG_INFINITY,
        };
        for card in self.arena.to_node(node).cards() {
            let Some(r) = before.get(&card.id) else {
                continue;
            };
            was.x0 = was.x0.min(r.x);
            was.x1 = was.x1.max(r.x + r.w);
            was.y0 = was.y0.min(r.y);
            was.y1 = was.y1.max(r.y + r.h);
        }
        let is = self.extent_of(now, node);
        differ(was.x0, is.x0)
            || differ(was.x1, is.x1)
            || differ(was.y0, is.y0)
            || differ(was.y1, is.y1)
    }

    fn below(
        &self,
        now: &HashMap<String, Rect>,
        before: &HashMap<String, Rect>,
        node: NodeId,
    ) -> Option<String> {
        match self.arena.get(node) {
            Item::Cut { kids, .. } => {
                return kids
                    .iter()
                    .find_map(|kid| self.below(now, before, kid.node));
            }
            Item::Box { inner, .. } => {
                if let Some(found) = self.below(now, before, *inner) {
                    return Some(found);
                }
            }
            Item::Card(_) => {}
        }
        if !self.moved(now, before, node) {
            return None;
        }
        let has = self.extent_of(now, node);
        let w = has.x1 - has.x0;
        let mut h = has.y1 - has.y0;
        let nx = self.need(now, before, node, Axis::X);
        let mut ny = self.need(now, before, node, Axis::Y);
        if w >= nx - 0.5 && h >= ny - 0.5 {
            return None;
        }
        let id = match self.arena.get(node) {
            Item::Card(card) => {
                h -= self.above[&card.id];
                ny -= self.above[&card.id];
                card.id.clone()
            }
            Item::Box { id, .. } => id.clone(),
            Item::Cut { .. } => String::new(),
        };
        Some(format!(
            "card {id} would be {}x{}, below its minimum {}x{}",
            text(js_round(w)),
            text(js_round(h)),
            text(js_round(nx)),
            text(js_round(ny))
        ))
    }

    // ---- splitting ------------------------------------------------------------------------------------------

    /// The position to cut a card at: the line inside it nearest its centre that leaves both halves their minimum,
    /// or a new line at the centre clamped to the range where both fit; `None` when the card is fixed or drawn no
    /// wider than the corridor of the cut.
    fn cut_at(&self, card: &Cell, axis: Axis, new_line: bool) -> Option<(Option<usize>, f64)> {
        if card.fixed {
            return None;
        }
        let a = self.arr(axis);
        let (lo, hi) = (card.lo(axis), card.hi(axis));
        let plane = self.plane();
        let per = match card.size(axis) {
            Some(own) => {
                let span = a[hi] - a[lo];
                own / if span == 0.0 { 1.0 } else { span }
            }
            None => geometry::share_per_span(&plane, axis),
        };
        let read = geometry::lines_read(&plane, axis);
        let half = geometry::half_corridor(&plane, axis);
        let inset_lo = geometry::card_inset(&plane, axis, card, End::Lo, &read);
        let inset_hi = geometry::card_inset(&plane, axis, card, End::Hi, &read);
        let mid = (a[lo] + a[hi]) / 2.0;
        let min = self.min_on(axis);
        let mut lowest = a[lo] + (min + inset_lo + half) / per;
        let mut highest = a[hi] - (min + half + inset_hi) / per;
        if lowest > highest {
            if a[lo] + (inset_lo + half) / per >= mid || a[hi] - (half + inset_hi) / per <= mid {
                return None;
            }
            lowest = mid;
            highest = mid;
        }
        let mut line: Option<usize> = None;
        if !new_line {
            for i in lo + 1..hi {
                if a[i] < lowest || a[i] > highest {
                    continue;
                }
                if line.is_none_or(|line| (a[i] - mid).abs() < (a[line] - mid).abs()) {
                    line = Some(i);
                }
            }
        }
        if let Some(line) = line {
            return Some((Some(line), a[line]));
        }
        Some((None, mid.max(lowest).min(highest)))
    }

    /// Whether every card is drawn with a width and a height, the cards of `flat` apart.
    fn has_area(&self, flat: &HashSet<String>) -> bool {
        self.rects()
            .iter()
            .all(|(id, r)| flat.contains(id) || (r.w > 0.0 && r.h > 0.0))
    }

    /// The cards drawn with no width or no height.
    fn flat(&self) -> HashSet<String> {
        self.rects()
            .into_iter()
            .filter(|(_, r)| r.w.is_nan() || r.w <= 0.0 || r.h.is_nan() || r.h <= 0.0)
            .map(|(id, _)| id)
            .collect()
    }

    fn extents(&self, axis: Axis) -> HashMap<String, f64> {
        self.rects()
            .into_iter()
            .map(|(id, r)| (id, if axis == Axis::X { r.w } else { r.h }))
            .collect()
    }

    /// Whether every card has an area and every card that was there the smaller of its size and the minimum. A card
    /// drawn below that size by no more than a relative 1e-9 of it still has it: the fractions of a cut round in their
    /// last bits ([the rules](../../../../packages/soksak/docs/layout.md#the-rules)).
    fn still_fits(
        &self,
        axis: Axis,
        before: &HashMap<String, f64>,
        flat: &HashSet<String>,
    ) -> bool {
        if !self.has_area(flat) {
            return false;
        }
        self.extents(axis)
            .iter()
            .all(|(id, now)| match before.get(id) {
                None => true,
                Some(was) => {
                    let floor = self.min_on(axis).min(*was);
                    *now >= floor - floor * 1e-9
                }
            })
    }

    /// Whether `split` of the card `id` along `axis` would succeed.
    pub fn can_split(&mut self, id: &str, axis: Option<Axis>) -> bool {
        let Some(axis) = axis else { return false };
        let Some(card) = self.card(id).cloned() else {
            return false;
        };
        if self.cut_at(&card, axis, false).is_none() {
            return false;
        }
        let before = self.to_node();
        let seq = self.seq;
        let ok = self.split_at(id, axis, &Value::Null, false).is_ok();
        self.load(&before);
        self.seq = seq;
        ok
    }

    /// Cuts one card in two: the card keeps the near half and the new card takes the far half. Returns the id of the
    /// new card; a refusal changes nothing.
    pub fn split(&mut self, id: &str, axis: &str, init: &Value) -> Result<String, String> {
        let Some(axis) = Axis::parse(axis) else {
            return Err(format!("unknown axis {axis}; use x or y"));
        };
        self.split_at(id, axis, init, false)
    }

    /// Cuts a card and puts the new one on a named side.
    pub fn split_toward(&mut self, id: &str, side: &str, init: &Value) -> Result<String, String> {
        let Some(side) = Side::parse(side) else {
            return Err(unknown_side(side));
        };
        self.split_at(id, side.axis(), init, !side.after())
    }

    fn split_at(
        &mut self,
        id: &str,
        axis: Axis,
        init: &Value,
        first: bool,
    ) -> Result<String, String> {
        let wanted = init.get("id").and_then(Value::as_str);
        if let Some(wanted) = wanted
            && self.taken(wanted)
        {
            return Err(format!("card {wanted} is a member of the layout"));
        }
        let Some(card) = self.card(id).cloned() else {
            return Err(format!("card {id} is not a member of the layout"));
        };
        if card.fixed {
            return Err(format!("card {id} is fixed and does not split"));
        }
        let new_line = init.get("newLine").and_then(Value::as_bool) == Some(true);
        let Some((line, _)) = self.cut_at(&card, axis, new_line) else {
            // default: a card that the grid has not placed splits from an empty rectangle.
            let r = self.rect(id).unwrap_or(Rect {
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
            });
            let w = if axis == Axis::X { 0.0 } else { r.w };
            let h = if axis == Axis::Y {
                0.0
            } else {
                r.h - self.above[id]
            };
            let size = format!("{}x{}", text(js_round(w)), text(js_round(h)));
            if self.min_on(axis) == 0.0 {
                return Err(format!("card {id} would be {size} and have no area"));
            }
            return Err(format!(
                "card {id} would be {size}, below its minimum {}x{}",
                text(js_round(self.min_w)),
                text(js_round(self.min_h))
            ));
        };
        let undo = self.to_node();
        let leaf = self.leaves[id];
        let drawn_before = self.rect_map();
        let mut f = 0.5;
        if let Some(line) = line {
            let slot = self.spots[&leaf];
            let inset = self.insets[&leaf];
            let extent = self.size(axis);
            let u = self.unit[ix(axis)];
            let at = self.arr(axis)[line] * extent;
            let near = at - u / 2.0 - (slot.lo(axis) * extent + inset.lo(axis));
            let far = slot.hi(axis) * extent - inset.hi(axis) - at - u / 2.0;
            if near > 0.0 && far > 0.0 {
                f = near / (near + far);
            }
        }
        let fresh_id = match wanted {
            Some(wanted) => wanted.to_string(),
            None => self.next_id(),
        };
        let mut fresh = Card {
            id: fresh_id.clone(),
            data: init.get("data").cloned(),
            fixed: false,
            width: None,
            height: None,
        };
        if let Some(alongside) = card.size(other(axis)) {
            // a declared size is finite, so it stays finite here.
            fresh.set_size(other(axis), Finite::try_from(alongside).ok());
        }
        let whole = card.size(axis);
        if let Some(whole) = whole {
            let (mine, theirs) = if first { (1.0 - f, f) } else { (f, 1.0 - f) };
            if let Item::Card(node) = self.arena.get_mut(leaf) {
                // a finite size times a fraction from 0 to 1 is finite.
                node.set_size(axis, Finite::try_from(whole * mine).ok());
            }
            fresh.set_size(axis, Finite::try_from(whole * theirs).ok());
        }
        if whole.is_none() && line.is_none() {
            let side = match (axis, first) {
                (Axis::X, true) => Side::Left,
                (Axis::X, false) => Side::Right,
                (Axis::Y, true) => Side::Top,
                (Axis::Y, false) => Side::Bottom,
            };
            let mut arena = std::mem::take(&mut self.arena);
            let made =
                cuts::insert_beside(&mut arena, self.root, self, leaf, side, &Node::Card(fresh));
            self.arena = arena;
            match made {
                Ok(root) => self.root = root,
                Err(error) => {
                    self.load(&undo);
                    return Err(error);
                }
            }
        } else {
            let fresh = self.arena.add(Item::Card(fresh));
            let kids = if first {
                vec![
                    Kid {
                        share: f,
                        node: fresh,
                    },
                    Kid {
                        share: 1.0 - f,
                        node: leaf,
                    },
                ]
            } else {
                vec![
                    Kid {
                        share: f,
                        node: leaf,
                    },
                    Kid {
                        share: 1.0 - f,
                        node: fresh,
                    },
                ]
            };
            let cut = self.arena.add(Item::Cut { axis, kids });
            self.put(leaf, cut);
        }
        self.derive();
        self.commit();
        self.keep_fixed(&drawn_before);
        if let Some(below) = self.below_minimum(&drawn_before) {
            self.load(&undo);
            return Err(below);
        }
        Ok(fresh_id)
    }

    fn next_id(&mut self) -> String {
        loop {
            self.seq += 1;
            let id = format!("card-{}", self.seq);
            if !self.taken(&id) {
                return id;
            }
        }
    }

    // ---- closing and moving ---------------------------------------------------------------------------------

    fn removable(&self, id: &str) -> bool {
        let Some(card) = self.card(id) else {
            return false;
        };
        if card.fixed {
            return false;
        }
        self.list.iter().filter(|card| !card.fixed).count() > 1
    }

    /// Whether `close` would remove the card or the box `id`.
    pub fn can_close(&self, id: &str) -> bool {
        if self.boxes.contains_key(id) {
            return self.box_closing(id);
        }
        self.closing(id)
    }

    fn box_closing(&self, id: &str) -> bool {
        let node = self.boxes[id];
        let inside: HashSet<String> = self
            .arena
            .to_node(node)
            .cards()
            .iter()
            .map(|card| card.id.clone())
            .collect();
        if !self
            .list
            .iter()
            .any(|card| !card.fixed && !inside.contains(&card.id))
        {
            return false;
        }
        let Some(&(holder, Some(at))) = self.up.get(&node) else {
            return false;
        };
        self.arena
            .kids(holder)
            .iter()
            .enumerate()
            .any(|(k, kid)| k != at && !self.holds_fixed(kid.node))
    }

    fn holds_fixed(&self, node: NodeId) -> bool {
        matches!(self.arena.get(node), Item::Card(card) if card.fixed)
    }

    fn closing(&self, id: &str) -> bool {
        if !self.removable(id) {
            return false;
        }
        let Some(&(holder, Some(i))) = self.up.get(&self.departing(self.leaves[id])) else {
            return false;
        };
        self.arena
            .kids(holder)
            .iter()
            .enumerate()
            .any(|(k, kid)| k != i && !self.holds_fixed(kid.node))
    }

    /// Removes a card, or a box with every card inside it; the other kids of its cut that are no fixed card take its
    /// share by one factor. Returns false and changes nothing when the card or the box cannot close.
    pub fn close(&mut self, id: &str) -> bool {
        if self.boxes.contains_key(id) {
            if !self.box_closing(id) {
                return false;
            }
        } else if !self.closing(id) {
            return false;
        }
        let leaving = match self.boxes.get(id) {
            Some(&node) => node,
            None => self.departing(self.leaves[id]),
        };
        let leaving_id = match self.arena.get(leaving) {
            Item::Box { id, .. } => id.clone(),
            _ => id.to_string(),
        };
        let undo = self.to_node();
        let drawn_before = self.rect_map();
        let cards: Vec<(String, bool)> = self
            .list
            .iter()
            .map(|card| (card.id.clone(), card.fixed))
            .collect();
        let mut arena = std::mem::take(&mut self.arena);
        let made = cuts::withdraw_node(&mut arena, self.root, &leaving_id, &cards, self);
        self.arena = arena;
        match made {
            Ok((root, _)) => self.root = root,
            Err(_) => {
                self.load(&undo);
                return false;
            }
        }
        self.derive();
        self.commit();
        self.keep_fixed(&drawn_before);
        true
    }

    /// Whether a card spanning the whole plane can be placed on this boundary.
    pub fn can_insert_at(&self, axis: Axis, line: f64) -> bool {
        self.standing(axis, line).is_some()
    }

    fn standing(&self, axis: Axis, line: f64) -> Option<usize> {
        let last = (self.arr(axis).len() - 1) as f64;
        match self.arena.get(self.root) {
            Item::Cut { axis: along, kids } if *along == axis => {
                if let Some(at) = kids
                    .iter()
                    .position(|kid| self.on(kid.node, axis).0 as f64 == line)
                {
                    return Some(at);
                }
                if line == last { Some(kids.len()) } else { None }
            }
            _ => {
                if line == 0.0 {
                    Some(0)
                } else if line == last {
                    Some(1)
                } else {
                    None
                }
            }
        }
    }

    /// Inserts a card at a boundary, spanning the whole plane on the other axis, as a kid of the root cut along
    /// `axis`. Returns its id, or `None` when the boundary, the size or the result is refused.
    pub fn insert_at(&mut self, axis: Axis, line: f64, init: &Value) -> Option<String> {
        if !init.is_object() {
            return None;
        }
        let wanted = init.get("id").and_then(Value::as_str);
        if let Some(wanted) = wanted
            && self.taken(wanted)
        {
            return None;
        }
        let extent = self.size(axis);
        let size = init.get("size").and_then(Value::as_f64)?;
        if !size.is_finite() || size < 0.0 || size >= extent {
            return None;
        }
        let at = self.standing(axis, line)?;
        let was = self.extents(axis);
        let empty = self.flat();
        let undo = self.to_node();
        let id = match wanted {
            Some(wanted) => wanted.to_string(),
            None => self.next_id(),
        };
        let mut fresh = Card {
            id: id.clone(),
            data: init.get("data").cloned(),
            fixed: false,
            width: None,
            height: None,
        };
        // size is finite: a size that is not was refused above.
        fresh.set_size(axis, Finite::try_from(size).ok());
        let (before, after) = match axis {
            Axis::X => (Side::Left, Side::Right),
            Axis::Y => (Side::Top, Side::Bottom),
        };
        let last = (self.arr(axis).len() - 1) as f64;
        let target = if line == 0.0 || line == last {
            self.root
        } else {
            self.arena.kids(self.root)[at - 1].node
        };
        let drawn_before = self.rect_map();
        let mut arena = std::mem::take(&mut self.arena);
        let made = cuts::insert_beside(
            &mut arena,
            self.root,
            self,
            target,
            if line == 0.0 { before } else { after },
            &Node::Card(fresh),
        );
        self.arena = arena;
        match made {
            Ok(root) => self.root = root,
            Err(_) => {
                self.load(&undo);
                return None;
            }
        }
        self.derive();
        self.commit();
        self.keep_fixed(&drawn_before);
        if !self.still_fits(axis, &was, &empty) {
            self.load(&undo);
            return None;
        }
        Some(id)
    }

    /// Moves a card that spans the whole plane, a kid of the root cut along `axis`, to another boundary of the root.
    pub fn move_to(&mut self, id: &str, axis: Axis, line: f64) -> bool {
        let Some(card) = self.card(id).cloned() else {
            return false;
        };
        let root = self.root;
        let leaf = self.leaves[id];
        let from = match self.arena.get(root) {
            Item::Cut { axis: along, kids } if *along == axis => {
                match kids.iter().position(|kid| kid.node == leaf) {
                    Some(from) => from,
                    None => return false,
                }
            }
            _ => return false,
        };
        if line == card.lo(axis) as f64 || line == card.hi(axis) as f64 {
            return true;
        }
        let Some(mut at) = self.standing(axis, line) else {
            return false;
        };
        let before = self.to_node();
        let empty = self.flat();
        let kid = self.arena.kids_mut(root).remove(from);
        if at > from {
            at -= 1;
        }
        self.arena.kids_mut(root).insert(at, kid);
        self.derive();
        self.commit();
        if !self.has_area(&empty) {
            self.load(&before);
            return false;
        }
        true
    }

    /// Every boundary a plane-spanning card could stand on.
    pub fn standings(&self, axis: Axis) -> Vec<usize> {
        let last = self.arr(axis).len() - 1;
        match self.arena.get(self.root) {
            Item::Cut { axis: along, kids } if *along == axis => {
                let mut out: Vec<usize> =
                    kids.iter().map(|kid| self.on(kid.node, axis).0).collect();
                out.push(last);
                out
            }
            _ => vec![0, last],
        }
    }

    /// Moves a card to one side of another: a REMOVE and an ADD as one change. Returns false and changes nothing when
    /// either is refused.
    pub fn move_card(&mut self, id: &str, target: &str, side: &str) -> bool {
        if Side::parse(side).is_none() {
            return false;
        }
        let (Some(card), Some(_)) = (self.card(id).cloned(), self.card(target)) else {
            return false;
        };
        if id == target || card.fixed {
            return false;
        }
        let Item::Card(leaf) = self.arena.get(self.leaves[id]).clone() else {
            return false;
        };
        let before = self.to_node();
        if !self.close(id) {
            return false;
        }
        let targets = [target.to_string()];
        if self
            .by_cuts(|arena, root, grid| {
                cuts::insert_node(arena, root, grid, &targets, side, &Node::Card(leaf))
            })
            .is_err()
        {
            self.load(&before);
            return false;
        }
        true
    }

    /// Whether `move_card` would succeed, without performing it.
    pub fn can_move(&mut self, id: &str, target: &str, side: &str) -> bool {
        let before = self.to_node();
        let seq = self.seq;
        let ok = self.move_card(id, target, side);
        self.load(&before);
        self.seq = seq;
        ok
    }

    /// The px size of a node on an axis as the grid draws it now, its corridors and frames left out.
    fn content(&self, arena: &Arena, node: NodeId, axis: Axis) -> f64 {
        let (Some(slot), Some(inset)) = (self.spots.get(&node), self.insets.get(&node)) else {
            // default: a node that is not placed and keeps no size has no content size.
            return self.held_of(arena, node, axis, self.unit).unwrap_or(0.0);
        };
        let frames = if self.held_of(arena, node, axis, self.unit).is_none() {
            self.frame_of(arena, node, axis, self.unit)
        } else {
            0.0
        };
        (slot.hi(axis) - slot.lo(axis)) * self.size(axis) - inset.lo(axis) - inset.hi(axis) - frames
    }
}

impl Input for Grid {
    fn taken(&self, id: &str) -> bool {
        Grid::taken(self, id)
    }

    fn keeps(&self, arena: &Arena, node: NodeId, axis: Axis) -> bool {
        matches!(arena.get(node), Item::Card(card) if card.fixed)
            || self.held_of(arena, node, axis, self.unit).is_some()
    }

    fn content(&self, arena: &Arena, node: NodeId, axis: Axis) -> f64 {
        Grid::content(self, arena, node, axis)
    }

    fn corridor(&self, axis: Axis) -> f64 {
        self.unit[ix(axis)]
    }

    fn frame(&self, arena: &Arena, node: NodeId, axis: Axis) -> f64 {
        self.frame_of(arena, node, axis, self.unit)
    }
}

/// The id of a box node.
fn box_id(arena: &Arena, node: NodeId) -> &str {
    match arena.get(node) {
        Item::Box { id, .. } => id,
        _ => "",
    }
}

/// A frame mode: `corridor` or `none`; another value is refused.
fn frame_mode(mode: &Value) -> Result<bool, String> {
    match mode.as_str() {
        Some("corridor") => Ok(false),
        Some("none") => Ok(true),
        _ => Err(format!(
            "soksak: frames is {}; use \"corridor\" or \"none\"",
            json_text(mode)
        )),
    }
}

/// A number rounded to the nearest whole number, a half rounded up, as the texts of the layout write a size.
pub fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}
