//! The card grid ([R5](../../soksak/docs/layout.md#the-rules)): a slicing tree of cuts, boxes and cards over a plane gives the rect of each
//! card and each box, and the rects give the rules and the dividers between the cards. Every length is in points.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Coordinates nearer than this are one line, and a room short by less than this holds: the sums of two rows differ by rounding alone.
const NEAR: f64 = 1e-6;

/// Axis is the direction along which a cut places its kids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
}

/// Node is a node of the slicing tree, in the form of the stored layout.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged, expecting = "a node is no cut, box or card")]
pub enum Node {
    Cut {
        cut: Axis,
        kids: Vec<Kid>,
    },
    Box {
        #[serde(rename = "box")]
        id: String,
        inner: Box<Node>,
    },
    Card {
        card: String,
        #[serde(default)]
        fixed: bool,
        width: Option<f64>,
        height: Option<f64>,
    },
}

/// Kid is a node of a cut with its share of the cut.
#[derive(Clone, Debug, Deserialize)]
pub struct Kid {
    pub share: f64,
    pub node: Node,
}

/// Frames states whether the frame of a box takes one corridor on its left, right and bottom, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Frames {
    Corridor,
    None,
}

/// Grid is the input of sizes: the tree, the plane, the gap, the least size of a card, and the height above the inner node of each box.
#[derive(Clone, Debug, Deserialize)]
pub struct Grid {
    pub tree: Node,
    pub width: f64,
    pub height: f64,
    pub gap: f64,
    pub least: Least,
    pub heads: BTreeMap<String, f64>,
    pub frames: Frames,
}

/// Least is the least size of a card, which the kids of a fraction keep together beside px sizes.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Least {
    pub width: f64,
    pub height: f64,
}

/// Rect is a rectangle in the plane.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Placed is a card with its rect and the lines of the plan at which its place starts and ends on each axis.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Placed {
    pub id: String,
    pub c0: usize,
    pub c1: usize,
    pub r0: usize,
    pub r1: usize,
    #[serde(flatten)]
    pub rect: Rect,
}

/// Plan is the answer of sizes: the corridor of each axis, the lines of each axis, the cards in the order of the tree, and the boxes.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Plan {
    pub corridor: [f64; 2],
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub cards: Vec<Placed>,
    pub boxes: BTreeMap<String, Rect>,
}

/// Rule is a drawn line: a virtual one across the plane, or a stretch at which cards meet.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Rule {
    pub key: String,
    pub axis: Axis,
    pub line: usize,
    #[serde(rename = "virtual")]
    pub across: bool,
    #[serde(flatten)]
    pub rect: Rect,
}

/// Divider is the grab area of a stretch at which cards meet.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Divider {
    pub key: String,
    pub axis: Axis,
    pub line: usize,
    #[serde(flatten)]
    pub rect: Rect,
}

/// Lines is the answer of lines.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Lines {
    pub rules: Vec<Rule>,
    pub dividers: Vec<Divider>,
}

/// A span of a rect on one axis.
#[derive(Clone, Copy)]
struct Span {
    from: f64,
    to: f64,
}

impl Axis {
    fn of<T>(self, x: T, y: T) -> T {
        match self {
            Axis::X => x,
            Axis::Y => y,
        }
    }
}

/// What a node takes on an axis before any room is shared.
#[derive(Clone, Copy)]
struct Need {
    /// Whether the node keeps a px size whatever its share.
    held: bool,
    /// The gaps, frames and heads of its longest chain.
    hard: f64,
    /// The px sizes of its cards beside them.
    px: f64,
    /// The frames and heads of the boxes that hold the node whole.
    frames: f64,
}

/// sizes places the tree in the plane by R5.
pub fn sizes(grid: &Grid) -> Result<Plan, String> {
    for (name, value) in [
        ("width", grid.width),
        ("height", grid.height),
        ("gap", grid.gap),
        ("least width", grid.least.width),
        ("least height", grid.least.height),
    ]
    .into_iter()
    .chain(grid.heads.iter().map(|(id, px)| (id.as_str(), *px)))
    {
        measure(name, value)?;
    }
    check(&grid.tree)?;
    let corridor = [grid.corridor(Axis::X), grid.corridor(Axis::Y)];
    let mut placing = Placing {
        grid,
        corridor,
        cards: Vec::new(),
        boxes: BTreeMap::new(),
    };
    let plane = [
        Span {
            from: 0.0,
            to: grid.width,
        },
        Span {
            from: 0.0,
            to: grid.height,
        },
    ];
    placing.place(&grid.tree, plane, plane);
    let lines = |axis: usize| {
        let mut all: Vec<f64> = placing
            .cards
            .iter()
            .flat_map(|(_, _, slot)| [slot[axis].from, slot[axis].to])
            .collect();
        all.sort_by(f64::total_cmp);
        all.dedup_by(|next, line| *next - *line < NEAR);
        all
    };
    let (xs, ys) = (lines(0), lines(1));
    let line = |lines: &[f64], at: f64| {
        lines
            .partition_point(|line| *line <= at + NEAR)
            .saturating_sub(1)
    };
    let cards = placing
        .cards
        .iter()
        .map(|(id, rect, slot)| Placed {
            id: id.clone(),
            c0: line(&xs, slot[0].from),
            c1: line(&xs, slot[0].to),
            r0: line(&ys, slot[1].from),
            r1: line(&ys, slot[1].to),
            rect: *rect,
        })
        .collect();
    Ok(Plan {
        corridor,
        xs,
        ys,
        cards,
        boxes: placing.boxes,
    })
}

/// measure refuses a length that is no finite number from zero.
fn measure(name: &str, px: f64) -> Result<(), String> {
    if px.is_finite() && px >= 0.0 {
        return Ok(());
    }
    Err(format!(
        "placement: {name} is {px}; use a finite number from zero"
    ))
}

/// check refuses a tree whose sizes or shares place nothing.
fn check(node: &Node) -> Result<(), String> {
    match node {
        Node::Card {
            card,
            width,
            height,
            ..
        } => {
            for px in [width, height].into_iter().flatten() {
                measure(card, *px)?;
            }
            Ok(())
        }
        Node::Box { inner, .. } => check(inner),
        Node::Cut { kids, .. } => {
            if kids.is_empty() {
                return Err("placement: a cut holds no kid".into());
            }
            for kid in kids {
                if !(kid.share.is_finite() && kid.share > 0.0) {
                    return Err(format!(
                        "placement: a share is {}; use a finite number above zero",
                        kid.share
                    ));
                }
                check(&kid.node)?;
            }
            Ok(())
        }
    }
}

impl Grid {
    /// The px of the frames of one box on an axis per point of the corridor.
    fn frame(&self, axis: Axis) -> f64 {
        match self.frames {
            Frames::Corridor => axis.of(2.0, 1.0),
            Frames::None => 0.0,
        }
    }

    fn head(&self, id: &str, axis: Axis) -> f64 {
        // default: a box without a head in heads has nothing above its inner node.
        axis.of(0.0, self.heads.get(id).copied().unwrap_or(0.0))
    }

    /// The corridor of an axis: the largest up to the gap at which the gaps, frames and heads of each chain fit the plane. A chain is a
    /// sum a + b * corridor, so each step takes the longest chain and the corridor at which that one fits, and no chain returns.
    fn corridor(&self, axis: Axis) -> f64 {
        let extent = axis.of(self.width, self.height);
        let mut corridor = self.gap;
        loop {
            let (fixed, each) = self.chain(&self.tree, axis, corridor);
            if fixed + each * corridor <= extent + NEAR {
                return corridor;
            }
            let fits = if each > 0.0 {
                ((extent - fixed) / each).max(0.0)
            } else {
                0.0
            };
            if fits == 0.0 {
                return 0.0;
            }
            corridor = fits;
        }
    }

    /// The longest chain of a node on an axis at a corridor: its heads and its count of corridors.
    fn chain(&self, node: &Node, axis: Axis, corridor: f64) -> (f64, f64) {
        match node {
            Node::Card { .. } => (0.0, 0.0),
            Node::Box { id, inner } => {
                let (fixed, each) = self.chain(inner, axis, corridor);
                (fixed + self.head(id, axis), each + self.frame(axis))
            }
            Node::Cut { cut, kids } => {
                let chains = kids.iter().map(|kid| self.chain(&kid.node, axis, corridor));
                if *cut == axis {
                    return chains.fold((0.0, kids.len() as f64 - 1.0), |sum, chain| {
                        (sum.0 + chain.0, sum.1 + chain.1)
                    });
                }
                let length = |chain: &(f64, f64)| chain.0 + chain.1 * corridor;
                chains.fold((0.0, 0.0), |longest, chain| {
                    if length(&chain) > length(&longest) {
                        chain
                    } else {
                        longest
                    }
                })
            }
        }
    }

    fn need(&self, node: &Node, axis: Axis, corridor: f64) -> Need {
        match node {
            Node::Card { width, height, .. } => {
                let px = axis.of(width, height);
                Need {
                    held: px.is_some(),
                    hard: 0.0,
                    px: px.unwrap_or(0.0),
                    frames: 0.0,
                }
            }
            Node::Box { id, inner } => {
                let inner = self.need(inner, axis, corridor);
                let own = self.head(id, axis) + self.frame(axis) * corridor;
                Need {
                    hard: inner.hard + own,
                    frames: inner.frames + own,
                    ..inner
                }
            }
            Node::Cut { cut, kids } => {
                let needs: Vec<Need> = kids
                    .iter()
                    .map(|kid| self.need(&kid.node, axis, corridor))
                    .collect();
                if *cut == axis {
                    return Need {
                        held: needs.iter().all(|need| need.held),
                        hard: needs.iter().map(|need| need.hard).sum::<f64>()
                            + (kids.len() as f64 - 1.0) * corridor,
                        px: needs.iter().map(|need| need.px).sum(),
                        frames: 0.0,
                    };
                }
                // Across its axis a cut is as long as its longest kid, and the longest px size of a kid that keeps one is its own.
                let held = needs.iter().any(|need| need.held);
                let hard = needs.iter().map(|need| need.hard).fold(0.0, f64::max);
                let whole = needs
                    .iter()
                    .filter(|need| need.held == held)
                    .map(|need| need.hard + need.px)
                    .fold(hard, f64::max);
                Need {
                    held,
                    hard,
                    px: whole - hard,
                    frames: 0.0,
                }
            }
        }
    }

    /// The length of each kid of a cut along its axis, whose sum and gaps are the room.
    fn kid_sizes(&self, axis: Axis, kids: &[Kid], room: f64, corridor: f64) -> Vec<f64> {
        let room = (room - (kids.len() as f64 - 1.0) * corridor).max(0.0);
        let needs: Vec<Need> = kids
            .iter()
            .map(|kid| self.need(&kid.node, axis, corridor))
            .collect();
        let sum = |of: &dyn Fn(usize) -> f64| (0..kids.len()).map(of).sum::<f64>();
        let hard = sum(&|i| needs[i].hard);
        if hard > room + NEAR {
            // Heads alone are longer than the plane: no card has a length, and the heads share the room.
            return needs.iter().map(|need| room * need.hard / hard).collect();
        }
        let fixed: Vec<bool> = kids
            .iter()
            .zip(&needs)
            .map(|(kid, need)| need.held && matches!(kid.node, Node::Card { fixed: true, .. }))
            .collect();
        let fixed_px = sum(&|i| if fixed[i] { needs[i].px } else { 0.0 });
        let px = sum(&|i| {
            if needs[i].held && !fixed[i] {
                needs[i].px
            } else {
                0.0
            }
        });
        let mut open: Vec<usize> = (0..kids.len()).filter(|&i| !needs[i].held).collect();
        let mut rest = room
            - sum(&|i| {
                if needs[i].held { needs[i].hard } else { 0.0 }
            });
        let least = axis.of(self.least.width, self.least.height);
        let open_whole: f64 = open.iter().map(|&i| needs[i].hard + needs[i].px).sum();
        if open.is_empty() && fixed_px + px == 0.0 {
            // Each kid keeps a px size of zero, which has no proportion: the shares cover the plane.
            let shares = sum(&|i| kids[i].share);
            return (0..kids.len())
                .map(|i| needs[i].hard + rest * kids[i].share / shares)
                .collect();
        }
        // A fixed card shrinks only where the level does not hold one least card beside it, and alone it covers the level.
        let fixed_scale = if fixed_px == 0.0 {
            1.0
        } else if open.is_empty() && px == 0.0 {
            rest / fixed_px
        } else {
            ((rest - least.max(open_whole)).max(0.0) / fixed_px).min(1.0)
        };
        rest -= fixed_px * fixed_scale;
        let px_scale = if px == 0.0 {
            1.0
        } else if open.is_empty() {
            rest / px
        } else {
            ((rest - least.max(open_whole)).max(0.0) / px).min(1.0)
        };
        rest -= px * px_scale;
        let mut sizes: Vec<f64> = (0..kids.len())
            .map(|i| needs[i].hard + needs[i].px * if fixed[i] { fixed_scale } else { px_scale })
            .collect();
        // The px sizes deeper in the kids of a fraction shrink by one factor where the level does not hold them.
        let (open_hard, open_px) = open.iter().fold((0.0, 0.0), |sum, &i| {
            (sum.0 + needs[i].hard, sum.1 + needs[i].px)
        });
        let deep = if open_px == 0.0 {
            0.0
        } else {
            ((rest - open_hard) / open_px).clamp(0.0, 1.0)
        };
        // A kid of a fraction has at least what stands inside it, so the others share what it leaves until none is short.
        loop {
            let shares: f64 = open.iter().map(|&i| kids[i].share).sum();
            let left = (rest - open.iter().map(|&i| needs[i].frames).sum::<f64>()).max(0.0);
            for &i in &open {
                sizes[i] = needs[i].frames + left * kids[i].share / shares;
            }
            let count = open.len();
            open.retain(|&i| {
                let floor = needs[i].hard + needs[i].px * deep;
                let holds = sizes[i] >= floor - NEAR;
                if !holds {
                    sizes[i] = floor;
                    rest -= floor;
                }
                holds
            });
            if open.len() == count {
                return sizes;
            }
        }
    }
}

struct Placing<'a> {
    grid: &'a Grid,
    corridor: [f64; 2],
    cards: Vec<(String, Rect, [Span; 2])>,
    boxes: BTreeMap<String, Rect>,
}

impl Placing<'_> {
    /// Places a node in its rect `at`. Its `slot` reaches from line to line, so the corridors around the node are part of it.
    fn place(&mut self, node: &Node, at: [Span; 2], slot: [Span; 2]) {
        let rect = Rect {
            x: at[0].from,
            y: at[1].from,
            w: at[0].to - at[0].from,
            h: at[1].to - at[1].from,
        };
        match node {
            Node::Card { card, .. } => self.cards.push((card.clone(), rect, slot)),
            Node::Box { id, inner } => {
                self.boxes.insert(id.clone(), rect);
                let side = self.grid.frame(Axis::X) / 2.0 * self.corridor[0];
                let bottom = self.grid.frame(Axis::Y) * self.corridor[1];
                let inside = |span: Span, low: f64, high: f64| {
                    let from = (span.from + low).min(span.to);
                    Span {
                        from,
                        to: (span.to - high).max(from),
                    }
                };
                let within = [
                    inside(at[0], side, side),
                    inside(at[1], self.grid.head(id, Axis::Y), bottom),
                ];
                self.place(inner, within, slot);
            }
            Node::Cut { cut, kids } => {
                let axis = cut.of(0, 1);
                let corridor = self.corridor[axis];
                let lengths =
                    self.grid
                        .kid_sizes(*cut, kids, at[axis].to - at[axis].from, corridor);
                let mut from = at[axis].from;
                let mut line = slot[axis].from;
                for (i, (kid, length)) in kids.iter().zip(lengths).enumerate() {
                    // The last kid ends where the cut ends, so no rounding leaves the plane uncovered.
                    let last = i == kids.len() - 1;
                    let to = if last { at[axis].to } else { from + length };
                    let next = if last {
                        slot[axis].to
                    } else {
                        to + corridor / 2.0
                    };
                    let (mut at, mut slot) = (at, slot);
                    at[axis] = Span {
                        from: from.min(to),
                        to,
                    };
                    slot[axis] = Span {
                        from: line,
                        to: next,
                    };
                    self.place(&kid.node, at, slot);
                    from = to + corridor;
                    line = next;
                }
            }
        }
    }
}

/// lines gives the rules and the dividers between the cards of a plan: a virtual rule across the plane at each line inside it, and on each
/// stretch at which a card ends and another starts a rule and a grab area as wide as the larger of the gap and grab.
pub fn lines(plan: &Plan, gap: f64, grab: f64) -> Result<Lines, String> {
    measure("gap", gap)?;
    measure("grab", grab)?;
    let wide = gap.max(grab);
    let mut answer = Lines {
        rules: Vec::new(),
        dividers: Vec::new(),
    };
    for axis in [Axis::X, Axis::Y] {
        let (along, across) = (axis.of(&plan.xs, &plan.ys), axis.of(&plan.ys, &plan.xs));
        let (Some(&low), Some(&end)) = (across.first(), across.last()) else {
            continue;
        };
        let half = axis.of(plan.corridor[1], plan.corridor[0]) / 2.0;
        let name = axis.of("x", "y");
        // A rect by its place along the axis and its stretch on the other one.
        let rect = |at: f64, thick: f64, from: f64, to: f64| {
            let (start, run) = (at - thick / 2.0, (to - from).max(0.0));
            match axis {
                Axis::X => Rect {
                    x: start,
                    y: from,
                    w: thick,
                    h: run,
                },
                Axis::Y => Rect {
                    x: from,
                    y: start,
                    w: run,
                    h: thick,
                },
            }
        };
        for (line, &at) in along
            .iter()
            .enumerate()
            .take(along.len().saturating_sub(1))
            .skip(1)
        {
            answer.rules.push(Rule {
                key: format!("v{name}:{line}"),
                axis,
                line,
                across: true,
                rect: rect(at, 1.0, low, end),
            });
            for (from, to) in meetings(&plan.cards, axis, line) {
                answer.rules.push(Rule {
                    key: format!("s{name}:{line}:{from}"),
                    axis,
                    line,
                    across: false,
                    rect: rect(at, 1.0, across[from], across[to]),
                });
                // The grab area ends at the cards, half a corridor from a line inside the plane.
                let start = across[from] + if from == 0 { 0.0 } else { half };
                let stop = across[to] - if to == across.len() - 1 { 0.0 } else { half };
                answer.dividers.push(Divider {
                    key: format!("{name}:{line}:{from}"),
                    axis,
                    line,
                    rect: rect(at, wide, start, stop),
                });
            }
        }
    }
    Ok(answer)
}

/// The stretches of a line, in lines of the other axis, at which a card ends on it and another starts.
fn meetings(cards: &[Placed], axis: Axis, line: usize) -> Vec<(usize, usize)> {
    let cover = |end: fn(&Placed, Axis) -> usize| {
        let mut spans: Vec<(usize, usize)> = cards
            .iter()
            .filter(|card| end(card, axis) == line)
            .map(|card| axis.of((card.r0, card.r1), (card.c0, card.c1)))
            .collect();
        spans.sort_unstable();
        spans.dedup_by(|next, span| {
            let joins = next.0 <= span.1;
            if joins {
                span.1 = span.1.max(next.1);
            }
            joins
        });
        spans
    };
    let before = cover(|card, axis| axis.of(card.c1, card.r1));
    let after = cover(|card, axis| axis.of(card.c0, card.r0));
    before
        .iter()
        .flat_map(|a| after.iter().map(|b| (a.0.max(b.0), a.1.min(b.1))))
        .filter(|(from, to)| from < to)
        .collect()
}

/// Pixels is the device pixel grid of the window: the place of the plane in the window, the size of the plane and the device pixels of a
/// point.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Pixels {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

impl Pixels {
    /// An edge of the plane at the nearest device pixel of the window that the plane holds; halfway takes the larger.
    fn edge(&self, at: f64, axis: Axis) -> f64 {
        let (origin, extent) = (axis.of(self.x, self.y), axis.of(self.width, self.height));
        let low = (origin * self.scale - NEAR).ceil();
        let high = ((origin + extent) * self.scale + NEAR).floor().max(low);
        let pixel = ((origin + at) * self.scale + 0.5 + NEAR).floor();
        pixel.clamp(low, high) / self.scale - origin
    }

    fn rect(&self, rect: &mut Rect) {
        let (x, y) = (self.edge(rect.x, Axis::X), self.edge(rect.y, Axis::Y));
        rect.w = self.edge(rect.x + rect.w, Axis::X) - x;
        rect.h = self.edge(rect.y + rect.h, Axis::Y) - y;
        (rect.x, rect.y) = (x, y);
    }

    fn check(&self) -> Result<(), String> {
        for (name, value) in [("plane width", self.width), ("plane height", self.height)] {
            measure(name, value)?;
        }
        if self.x.is_finite() && self.y.is_finite() && self.scale.is_finite() && self.scale > 0.0 {
            return Ok(());
        }
        Err(format!(
            "placement: the plane stands at {}, {} on {} device pixels per point",
            self.x, self.y, self.scale
        ))
    }
}

/// plan_on_pixels puts the cards and the boxes of a plan on the device pixels. It is the last step of drawing: the lines are computed from the
/// plan before it, and no size is computed from its answer.
pub fn plan_on_pixels(mut plan: Plan, pixels: &Pixels) -> Result<Plan, String> {
    pixels.check()?;
    for card in &mut plan.cards {
        pixels.rect(&mut card.rect);
    }
    for rect in plan.boxes.values_mut() {
        pixels.rect(rect);
    }
    Ok(plan)
}

/// lines_on_pixels puts the rules and the dividers on the device pixels, as plan_on_pixels puts the cards.
pub fn lines_on_pixels(mut lines: Lines, pixels: &Pixels) -> Result<Lines, String> {
    pixels.check()?;
    for rule in &mut lines.rules {
        pixels.rect(&mut rule.rect);
    }
    for divider in &mut lines.dividers {
        pixels.rect(&mut divider.rect);
    }
    Ok(lines)
}
