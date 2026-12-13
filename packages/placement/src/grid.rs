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
    /// The gaps, frames and heads of its longest chain, below which it never goes.
    hard: f64,
    /// The gaps, frames and heads beside the px sizes that state its own length.
    cost: f64,
    /// Those px sizes, which one factor scales.
    px: f64,
    /// The frames and heads of the boxes that hold the node whole.
    frames: f64,
}

impl Need {
    /// The length at a factor of the px sizes.
    fn at(&self, factor: f64) -> f64 {
        self.hard.max(self.cost + self.px * factor)
    }

    /// The need of a node of a fraction that is at least `hard`, and `whole` with the px sizes inside it as declared.
    fn open(hard: f64, whole: f64) -> Need {
        Need {
            held: false,
            hard,
            cost: hard,
            px: whole - hard,
            frames: 0.0,
        }
    }
}

/// The factor of the px sizes at which the needs are as long as the room together, from 0. A need on its least length takes no part, and the
/// needs leave that length in the order of the factor that lifts them, so the factor follows from the sorted needs.
fn factor(needs: &[Need], room: f64) -> f64 {
    let lifts = |need: &Need| (need.hard - need.cost) / need.px;
    let mut scaled: Vec<&Need> = needs.iter().filter(|need| need.px > 0.0).collect();
    scaled.sort_by(|a, b| lifts(a).total_cmp(&lifts(b)));
    let least: f64 = needs.iter().map(|need| need.hard).sum();
    (1..=scaled.len())
        .rev()
        .map(|count| {
            let (free, px) = scaled[..count]
                .iter()
                .fold((room - least, 0.0), |sum, need| {
                    (sum.0 + need.hard - need.cost, sum.1 + need.px)
                });
            (free / px, lifts(scaled[count - 1]))
        })
        .find(|(factor, lift)| factor >= lift)
        .map_or(0.0, |(factor, _)| factor)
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
    /// The corridors that the frames of one box take on an axis.
    fn frame(&self, axis: Axis) -> usize {
        match self.frames {
            Frames::Corridor => axis.of(2, 1),
            Frames::None => 0,
        }
    }

    fn head(&self, id: &str, axis: Axis) -> f64 {
        // default: a box without a head in heads has nothing above its inner node.
        axis.of(0.0, self.heads.get(id).copied().unwrap_or(0.0))
    }

    /// The corridor of an axis: the largest up to the gap at which the gaps, frames and heads of each chain fit the plane. A chain of some
    /// heads and a count of corridors fits up to what the heads leave for each of them, so the shortest of those lengths is the corridor.
    fn corridor(&self, axis: Axis) -> f64 {
        let extent = axis.of(self.width, self.height);
        self.chains(&self.tree, axis)
            .into_iter()
            .filter(|(each, heads)| heads + *each as f64 * self.gap > extent + NEAR)
            .map(|(each, heads)| match each {
                0 => 0.0,
                each => ((extent - heads) / each as f64).max(0.0),
            })
            .fold(self.gap, f64::min)
    }

    /// The chains of a node on an axis: for each count of corridors the most px of heads. Of two chains of one count the other never decides.
    fn chains(&self, node: &Node, axis: Axis) -> BTreeMap<usize, f64> {
        let mut all = BTreeMap::new();
        let mut keep = |each: usize, heads: f64| {
            let most = all.entry(each).or_insert(heads);
            *most = heads.max(*most);
        };
        match node {
            Node::Card { .. } => keep(0, 0.0),
            Node::Box { id, inner } => {
                for (each, heads) in self.chains(inner, axis) {
                    keep(each + self.frame(axis), heads + self.head(id, axis));
                }
            }
            Node::Cut { cut, kids } if *cut == axis => {
                let start = BTreeMap::from([(kids.len() - 1, 0.0)]);
                return kids.iter().fold(start, |sums, kid| {
                    let mut next = BTreeMap::new();
                    for (each, heads) in self.chains(&kid.node, axis) {
                        for (count, sum) in &sums {
                            let most = next.entry(count + each).or_insert(0.0);
                            *most = f64::max(*most, sum + heads);
                        }
                    }
                    next
                });
            }
            Node::Cut { kids, .. } => {
                for kid in kids {
                    for (each, heads) in self.chains(&kid.node, axis) {
                        keep(each, heads);
                    }
                }
            }
        }
        all
    }

    fn need(&self, node: &Node, axis: Axis, corridor: f64) -> Need {
        match node {
            Node::Card { width, height, .. } => {
                let px = axis.of(width, height);
                Need {
                    held: px.is_some(),
                    hard: 0.0,
                    cost: 0.0,
                    px: px.unwrap_or(0.0),
                    frames: 0.0,
                }
            }
            Node::Box { id, inner } => {
                let inner = self.need(inner, axis, corridor);
                let own = self.head(id, axis) + self.frame(axis) as f64 * corridor;
                Need {
                    hard: inner.hard + own,
                    cost: inner.cost + own,
                    frames: inner.frames + own,
                    ..inner
                }
            }
            Node::Cut { cut, kids } => {
                let needs: Vec<Need> = kids
                    .iter()
                    .map(|kid| self.need(&kid.node, axis, corridor))
                    .collect();
                let sum = |of: fn(&Need) -> f64| needs.iter().map(of).sum::<f64>();
                let longest = |of: fn(&Need) -> f64| needs.iter().map(of).fold(0.0, f64::max);
                if *cut == axis {
                    let gaps = (kids.len() as f64 - 1.0) * corridor;
                    let hard = sum(|need| need.hard) + gaps;
                    if needs.iter().all(|need| need.held) {
                        return Need {
                            held: true,
                            hard,
                            cost: sum(|need| need.cost) + gaps,
                            px: sum(|need| need.px),
                            frames: 0.0,
                        };
                    }
                    return Need::open(hard, sum(|need| need.at(1.0)) + gaps);
                }
                // Across its axis a cut keeps the longest px size of its kids, with the gaps of that kid, and holds the gaps of every kid.
                let hard = longest(|need| need.hard);
                let own = needs
                    .iter()
                    .filter(|need| need.held)
                    .max_by(|a, b| (a.cost + a.px).total_cmp(&(b.cost + b.px)));
                match own {
                    Some(own) => Need {
                        hard,
                        frames: 0.0,
                        ..*own
                    },
                    None => Need::open(hard, longest(|need| need.at(1.0))),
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
        let open_whole: f64 = open.iter().map(|&i| needs[i].at(1.0)).sum();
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
        let sharing: Vec<Need> = (0..kids.len())
            .filter(|&i| needs[i].held && !fixed[i])
            .map(|i| needs[i])
            .collect();
        let sharing_hard: f64 = sharing.iter().map(|need| need.hard).sum();
        let px_scale = if px == 0.0 {
            1.0
        } else if open.is_empty() {
            factor(&sharing, rest + sharing_hard)
        } else {
            let left = (rest - least.max(open_whole)).max(0.0);
            factor(&sharing, left + sharing_hard).min(1.0)
        };
        rest -= sharing.iter().map(|need| need.at(px_scale)).sum::<f64>() - sharing_hard;
        let mut sizes: Vec<f64> = (0..kids.len())
            .map(|i| needs[i].at(if fixed[i] { fixed_scale } else { px_scale }))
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
                let side = self.grid.frame(Axis::X) as f64 / 2.0 * self.corridor[0];
                let bottom = self.grid.frame(Axis::Y) as f64 * self.corridor[1];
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
