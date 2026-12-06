//! The target search of a drop by the rule of sizes ([target search](../../../../docs/spec/groups.md#target-search)):
//! the hit areas are drawn on the current layout. A point resolves to a band of the side stack of one of its sides,
//! to the tab strip, the centre or the outer quarter of a content card, or to the header of a group card; a drag that
//! stays on one band of one line selects the run of kids between the band where it entered the line and the current
//! band.

use serde_json::{Value, json};

use super::groups::{GroupTree, box_in, level_ids};
use super::outline::Rect;
use super::state::{Axis, Node};
use super::tree::is_place;

/// The edge share of the body of a content card whose outer quarter is a side.
pub const DROP_EDGE: f64 = 0.25;

/// Where a drop lands: the ADD of the moving card beside `target` toward `side`, where `target` is a card, a box or
/// the ids of the kids of a cut and `band` is the index of the band from the outermost of the `of` bands of its line,
/// or the tab strip or the centre of a content card.
#[derive(Clone, Debug, PartialEq)]
pub enum DropTarget {
    Add {
        target: Vec<String>,
        side: &'static str,
        band: usize,
        of: usize,
    },
    Strip(String),
    Centre(String),
}

impl DropTarget {
    /// The target as the shared cases write it: `{kind, target, side, band, of}` of an add, whose target is an id
    /// or a list of ids, and `{kind, card}` of a tab strip and of a centre.
    pub fn to_json(&self) -> Value {
        match self {
            DropTarget::Add {
                target,
                side,
                band,
                of,
            } => {
                let target = match target.as_slice() {
                    [one] => json!(one),
                    many => json!(many),
                };
                json!({"kind": "add", "target": target, "side": side, "band": band, "of": of})
            }
            DropTarget::Strip(card) => json!({"kind": "strip", "card": card}),
            DropTarget::Centre(card) => json!({"kind": "centre", "card": card}),
        }
    }
}

/// The measures of the target search: the height of the tab strip of a content card, the edge share of the body of a
/// card, the standard width of a band and the margin that the bands of a side keep before the centre of the card.
/// `group` is set for a dragged group card, which holds cards and no tabs, so a tab strip is no target of it and is
/// part of the body of its card.
#[derive(Clone, Copy, Debug)]
pub struct TargetOptions {
    pub header_px: f64,
    pub edge: f64,
    pub band: f64,
    pub band_margin: f64,
    pub group: bool,
}

/// The band where a drag entered a line: its side, its line, its index from the outermost, and the cut across the
/// axis of the side that holds its node, named by the ids of its members, with the index of the kid there.
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    side: &'static str,
    line: f64,
    band: usize,
    cut: Option<String>,
    kid: usize,
}

/// A node of the chain of a point: the node, the node that holds it, the index of the node among the kids of a cut
/// that holds it, and its drawn rectangle. The root and the inner node of a box have no index.
struct Link<'a> {
    node: &'a Node,
    holder: Option<&'a Node>,
    at: Option<usize>,
    rect: Rect,
}

const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

fn axis_of(side: &str) -> Axis {
    if side == "left" || side == "right" {
        Axis::X
    } else {
        Axis::Y
    }
}

/// The sides at the start and at the end of an axis.
fn near(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "left",
        Axis::Y => "top",
    }
}

fn far(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "right",
        Axis::Y => "bottom",
    }
}

/// The coordinate of the side of a rectangle.
fn edge_of(r: Rect, side: &str) -> f64 {
    match side {
        "left" => r.x,
        "right" => r.x + r.w,
        "top" => r.y,
        _ => r.y + r.h,
    }
}

/// The ids of the members of a node, joined to name a cut.
fn cut_name(node: &Node) -> String {
    level_ids(node).join(" ")
}

impl GroupTree {
    /// The drawn rectangle of a node: of a card or a box its drawn rectangle, of a cut the smallest rectangle that
    /// holds the drawn rectangles of its kids.
    fn drawn_rect(&self, node: &Node) -> Rect {
        match node {
            // default: a card that the grid does not draw has an empty rectangle.
            Node::Card(card) => self.rect(&card.id).unwrap_or_default(),
            // default: a box that the grid does not draw has an empty rectangle.
            Node::Box { id, .. } => self.rect(id).unwrap_or_default(),
            Node::Cut { kids, .. } => kids
                .iter()
                .map(|(_, kid)| self.drawn_rect(kid))
                .reduce(|a, b| {
                    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
                    let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
                    Rect {
                        x: x0,
                        y: y0,
                        w: x1 - x0,
                        h: y1 - y0,
                    }
                })
                // default: a cut without kids holds no rectangle.
                .unwrap_or_default(),
        }
    }

    /// The nodes of the stored tree that hold the point, from the root to the innermost card, through the inner node
    /// of each box. The kids of a cut divide its extent at the middle of each corridor between their drawn
    /// rectangles, so every point of the plane lies in one kid.
    fn chain<'a>(&self, root: &'a Node, x: f64, y: f64) -> Vec<Link<'a>> {
        let mut out = vec![Link {
            node: root,
            holder: None,
            at: None,
            rect: self.drawn_rect(root),
        }];
        let mut current = root;
        loop {
            match current {
                Node::Box { inner, .. } => {
                    out.push(Link {
                        node: inner,
                        holder: Some(current),
                        at: None,
                        rect: self.drawn_rect(inner),
                    });
                    current = inner;
                }
                Node::Cut { axis, kids } => {
                    let p = if *axis == Axis::Y { y } else { x };
                    let rects: Vec<Rect> =
                        kids.iter().map(|(_, kid)| self.drawn_rect(kid)).collect();
                    let at = (0..kids.len() - 1)
                        .find(|&i| {
                            p < (edge_of(rects[i], far(*axis)) + edge_of(rects[i + 1], near(*axis)))
                                / 2.0
                        })
                        // default: a point after the middle of every pair of kids is in the last kid.
                        .unwrap_or(kids.len() - 1);
                    out.push(Link {
                        node: &kids[at].1,
                        holder: Some(current),
                        at: Some(at),
                        rect: rects[at],
                    });
                    current = &kids[at].1;
                }
                Node::Card(_) => return out,
            }
        }
    }

    /// The distance of a point inside the line toward `side`; from a top line it leaves out the tab strips and the
    /// group headers between the line and the point, which are targets of their own.
    fn within(&self, side: &str, line: f64, x: f64, y: f64, strip: f64) -> f64 {
        let mut dist = match side {
            "left" => x - line,
            "right" => line - x,
            "bottom" => line - y,
            _ => y - line,
        };
        if side == "top" {
            for id in self.cards() {
                let Some(r) = self.rect(&id) else { continue };
                if is_place(&id) || x < r.x || x > r.x + r.w {
                    continue;
                }
                let high = if self.is_group(&id) {
                    self.head()
                } else {
                    strip
                };
                let (a, b) = (line.max(r.y), y.min(r.y + high));
                if b > a {
                    dist -= b - a;
                }
            }
        }
        dist.max(0.0)
    }

    /// Resolves a drop at `x`, `y` as a drag that enters at that point, or `None` for a point on a window sidebar or
    /// in no card or box.
    pub fn target_at(&self, x: f64, y: f64, options: TargetOptions) -> Option<DropTarget> {
        self.drag_at(None, x, y, options).0
    }

    /// Resolves the drop of a drag at `x`, `y` whose anchor is `anchor`, `None` before the drag enters a line, and
    /// returns the anchor of the next point: the anchor while the point stays on its band of its line, the band of
    /// the point when it enters another, and `None` off the bands.
    pub fn drag_at(
        &self,
        anchor: Option<&Anchor>,
        x: f64,
        y: f64,
        mut options: TargetOptions,
    ) -> (Option<DropTarget>, Option<Anchor>) {
        if !x.is_finite() || !y.is_finite() {
            return (None, None);
        }
        if options.group {
            options.header_px = 0.0;
        }
        let holds = |r: Rect| x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
        let mut content: Option<String> = None;
        let mut group: Option<(String, Rect)> = None;
        for id in self.cards() {
            let Some(r) = self.rect(&id).filter(|r| holds(*r)) else {
                continue;
            };
            if !self.is_group(&id) {
                content = Some(id);
            } else if group
                .as_ref()
                .is_none_or(|(_, frame)| r.w * r.h < frame.w * frame.h)
            {
                group = Some((id, r));
            }
        }
        let root = self.root();
        if content.is_none() && group.is_none() && !holds(self.drawn_rect(&root)) {
            return (None, None);
        }
        let body = content
            .as_deref()
            .and_then(|id| self.rect(id))
            // default: a point outside every content card has an empty body.
            .unwrap_or_default();
        let in_strip =
            content.as_deref().is_some_and(|id| !is_place(id)) && y < body.y + options.header_px;
        let head = match (&content, &group) {
            (None, Some((id, _))) => self
                .head_rect(id)
                .filter(|head| y <= head.y + head.h)
                .map(|_| id.clone()),
            _ => None,
        };
        if !in_strip {
            let anywhere = content.is_none() && head.is_none();
            let (hit, next) = self.band_at(&root, x, y, options, head.as_deref(), anywhere, anchor);
            if hit.is_some() {
                return (hit, next);
            }
        }
        let hit = match (content, head) {
            (Some(card), _) if in_strip => Some(DropTarget::Strip(card)),
            (Some(card), _) if is_place(&card) => None,
            (Some(card), _) => Some(self.body_at(card, body, x, y, options)),
            (None, Some(group)) => box_in(&root, &group).and_then(|node| match node {
                Node::Box { inner, .. } => Some(DropTarget::Add {
                    target: level_ids(inner),
                    side: "right",
                    band: 0,
                    of: 0,
                }),
                _ => None,
            }),
            (None, None) => None,
        };
        (hit, None)
    }

    /// The target of a point in the body of the content card `card` in no band: its centre, or in the outer quarter
    /// the ADD beside it toward the nearest side.
    fn body_at(
        &self,
        card: String,
        body: Rect,
        x: f64,
        y: f64,
        options: TargetOptions,
    ) -> DropTarget {
        let (top, bottom) = (body.y + options.header_px, body.y + body.h);
        if bottom <= top || body.w.is_nan() || body.w <= 0.0 {
            return DropTarget::Centre(card);
        }
        let (px, py) = ((x - body.x) / body.w, (y - top) / (bottom - top));
        let edge = options.edge;
        if px > edge && px < 1.0 - edge && py > edge && py < 1.0 - edge {
            return DropTarget::Centre(card);
        }
        let nearest = px.min(1.0 - px).min(py.min(1.0 - py));
        let side = if nearest == px {
            "left"
        } else if nearest == 1.0 - px {
            "right"
        } else if nearest == py {
            "top"
        } else {
            "bottom"
        };
        DropTarget::Add {
            target: vec![card],
            side,
            band: 0,
            of: 0,
        }
    }

    /// The band of the side of the point whose distance divided by the distance that side has is the smallest, when
    /// the point lies in it, or always with `anywhere`. On the header of the group card `head` the chain ends at its
    /// box, so the bands are those of its left and its right side.
    #[allow(clippy::too_many_arguments)]
    fn band_at(
        &self,
        root: &Node,
        x: f64,
        y: f64,
        options: TargetOptions,
        head: Option<&str>,
        anywhere: bool,
        anchor: Option<&Anchor>,
    ) -> (Option<DropTarget>, Option<Anchor>) {
        let mut chain = self.chain(root, x, y);
        if let Some(head) = head
            && let Some(at) = chain
                .iter()
                .position(|link| matches!(link.node, Node::Box { id, .. } if id == head))
        {
            chain.truncate(at + 1);
        }
        let leaf = &chain[chain.len() - 1];
        let r = leaf.rect;
        let top = match leaf.node {
            Node::Card(card) if !is_place(&card.id) => options.header_px,
            _ => 0.0,
        };
        let (cx, cy) = (r.x + r.w / 2.0, r.y + top + (r.h - top) / 2.0);
        let sides: &[&'static str] = if head.is_some() { &SIDES[..2] } else { &SIDES };
        struct Choice {
            side: &'static str,
            dist: f64,
            width: f64,
            score: f64,
            line: f64,
            bands: Vec<Vec<String>>,
            stack: Vec<usize>,
            links: Vec<usize>,
        }
        let mut best: Option<Choice> = None;
        for &side in sides {
            let stack = side_stack(&chain, side);
            let line = edge_of(chain[stack[0]].rect, side);
            let (mut bands, mut links) = (Vec::new(), Vec::new());
            for (j, &link) in stack.iter().enumerate() {
                if let Some(target) = stack_target(&chain[link], side) {
                    bands.push(target);
                    links.push(j);
                }
            }
            if bands.is_empty() {
                continue;
            }
            let dist = self.within(side, line, x, y, options.header_px);
            let have =
                (self.within(side, line, cx, cy, options.header_px) - options.band_margin).max(1.0);
            let width = options.band.min(have / bands.len() as f64);
            let score = dist / have;
            if best.as_ref().is_none_or(|best| score < best.score) {
                best = Some(Choice {
                    side,
                    dist,
                    width,
                    score,
                    line,
                    bands,
                    stack,
                    links,
                });
            }
        }
        let Some(best) = best else {
            return (None, None);
        };
        if !(best.dist < best.bands.len() as f64 * best.width || anywhere) {
            return (None, None);
        }
        let at = (best.bands.len() - 1).min((best.dist / best.width).floor() as usize);
        let mut target = best.bands[at].clone();
        let stack: Vec<&Link> = best.stack.iter().map(|&link| &chain[link]).collect();
        let (cut, kid) = kid_of(&stack, best.links[at], best.side);
        let fresh = Anchor {
            side: best.side,
            line: best.line,
            band: at,
            cut: cut.clone(),
            kid,
        };
        let hit = |target: Vec<String>| DropTarget::Add {
            target,
            side: best.side,
            band: at,
            of: best.bands.len(),
        };
        let Some(anchor) = anchor.filter(|anchor| {
            anchor.side == best.side && anchor.line == best.line && anchor.band == at
        }) else {
            return (Some(hit(target)), Some(fresh));
        };
        if cut.is_some() && cut == anchor.cut && kid != anchor.kid {
            let holder = (1..=best.links[at])
                .rev()
                .map(|j| stack[j - 1].node)
                .find(|node| Some(cut_name(node)) == cut);
            if let Some(Node::Cut { kids, .. }) = holder {
                target = kids[kid.min(anchor.kid)..=kid.max(anchor.kid)]
                    .iter()
                    .flat_map(|(_, node)| level_ids(node))
                    .collect();
            }
        }
        (Some(hit(target)), Some(anchor.clone()))
    }
}

/// The side stack of `side`: the indices into the chain of its innermost link and of each link above it that ends on
/// the same screen line toward `side`, from the outermost in: the box of a node, a cut whose kid toward `side` is the
/// node below it, and a cut across the axis of `side`.
fn side_stack(chain: &[Link], side: &str) -> Vec<usize> {
    let (axis, after) = (axis_of(side), side == "right" || side == "bottom");
    let mut stack = vec![chain.len() - 1];
    for j in (1..chain.len()).rev() {
        let (link, holder) = (&chain[j], &chain[j - 1]);
        let shares = match (link.at, holder.node) {
            (None, _) => true,
            (Some(at), Node::Cut { axis: along, kids }) => {
                *along != axis || (after && at == kids.len() - 1) || (!after && at == 0)
            }
            (Some(_), _) => true,
        };
        if !shares {
            break;
        }
        stack.insert(0, j - 1);
    }
    stack
}

/// The target of a link of a side stack, or `None`: a card that is no window sidebar, a box, a cut across the axis of
/// `side` that holds no window sidebar, and the root cut that holds one as the content of the plane. A cut along the
/// axis of `side` is the target of its kid toward `side`, whose result it has, so it gives no band of its own.
fn stack_target(link: &Link, side: &str) -> Option<Vec<String>> {
    match link.node {
        Node::Card(card) => (!card.fixed && !is_place(&card.id)).then(|| vec![card.id.clone()]),
        Node::Box { id, .. } => Some(vec![id.clone()]),
        Node::Cut { axis, .. } if *axis == axis_of(side) => None,
        node => {
            let members = level_ids(node);
            if !members.iter().any(|id| is_place(id)) {
                return Some(members);
            }
            if link.holder.is_some() {
                return None;
            }
            Some(members.into_iter().filter(|id| !is_place(id)).collect())
        }
    }
}

/// The cut across the axis of `side` that holds the node of the band at the index `at` of the stack, through the cuts
/// along the axis of `side`, which give no band: its name and the index of the kid there, or `None` when a box or the
/// root comes first.
fn kid_of(stack: &[&Link], at: usize, side: &str) -> (Option<String>, usize) {
    let mut j = at;
    while j > 0 {
        let Some(index) = stack[j].at else { break };
        if let Node::Cut { axis, .. } = stack[j - 1].node
            && *axis != axis_of(side)
        {
            return (Some(cut_name(stack[j - 1].node)), index);
        }
        j -= 1;
    }
    (None, 0)
}
