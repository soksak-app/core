//! The two primitives of the rule of sizes over the slicing tree, and even shares
//! ([cuts](../../../../packages/soksak/docs/layout.md#cuts), [add and remove](../../../../packages/soksak/docs/layout.md#add-and-remove)).
//! REMOVE (`withdraw_node`) takes a member out of its cut, and the other kids that are no fixed card take its
//! fraction by one factor. ADD (`insert_node`) puts a node beside a target: along the cut of the target, an even cut
//! gives the node 1/(k+1) and keeps every ratio, and a cut that is not even gives the node half of the fraction of the
//! target; across it, the target is wrapped in a new cut of two halves. An operation changes the tree of the arena; the
//! grid lays it and refuses a result that draws a changed node below its minimum.

use std::collections::HashMap;

use soksak_sok::json_write::Finite;

use super::state::{Axis, Node};
use super::tree_arena::{Arena, Item, Kid, NodeId};

/// What an operation of the cuts reads of the grid.
pub trait Input {
    /// Whether an id names a card or a box of the grid.
    fn taken(&self, id: &str) -> bool;
    /// Whether a node keeps its size on an axis whatever its fraction: a fixed card, or a node drawn at a px size.
    fn keeps(&self, arena: &Arena, node: NodeId, axis: Axis) -> bool;
    /// The px size of a node on an axis as the grid draws it now, its corridors and frames left out; a new node has none.
    fn content(&self, arena: &Arena, node: NodeId, axis: Axis) -> f64;
    /// The corridor of an axis in px.
    fn corridor(&self, axis: Axis) -> f64;
    /// The px that the frames and the heads of a box take on an axis, of the boxes inside it included.
    fn frame(&self, arena: &Arena, node: NodeId, axis: Axis) -> f64;
}

/// The fractions under which two kids are of one size, so their cut is even.
const EVEN: f64 = 1e-9;

/// A side of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub fn parse(name: &str) -> Option<Side> {
        match name {
            "left" => Some(Side::Left),
            "right" => Some(Side::Right),
            "top" => Some(Side::Top),
            "bottom" => Some(Side::Bottom),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
            Side::Top => "top",
            Side::Bottom => "bottom",
        }
    }

    pub fn axis(self) -> Axis {
        match self {
            Side::Left | Side::Right => Axis::X,
            Side::Top | Side::Bottom => Axis::Y,
        }
    }

    /// Whether the side is after the node on its axis.
    pub fn after(self) -> bool {
        matches!(self, Side::Right | Side::Bottom)
    }
}

/// The refusal of an unknown side.
pub fn unknown_side(side: &str) -> String {
    format!("unknown side {side}; use left, right, top or bottom")
}

/// The cut of each node of the tree, and the node of each id.
pub struct Index {
    pub root: NodeId,
    pub parent: HashMap<NodeId, NodeId>,
    pub by_id: HashMap<String, NodeId>,
}

impl Index {
    pub fn new(arena: &Arena, root: NodeId) -> Index {
        let mut index = Index {
            root,
            parent: HashMap::new(),
            by_id: HashMap::new(),
        };
        index.enter(arena, root, None);
        index
    }

    pub fn enter(&mut self, arena: &Arena, node: NodeId, parent: Option<NodeId>) {
        if let Some(parent) = parent {
            self.parent.insert(node, parent);
        }
        match arena.get(node) {
            Item::Card(card) => {
                self.by_id.insert(card.id.clone(), node);
            }
            Item::Box { id, inner, .. } => {
                self.by_id.insert(id.clone(), node);
                let inner = *inner;
                self.enter(arena, inner, None);
            }
            Item::Cut { kids, .. } => {
                let kids: Vec<NodeId> = kids.iter().map(|kid| kid.node).collect();
                for kid in kids {
                    self.enter(arena, kid, Some(node));
                }
            }
        }
    }

    /// Writes each card of `node` that keeps a px size on `axis`, through nodes that keep one, and is no fixed card
    /// at the px size it is drawn at.
    fn keep_drawn(&self, arena: &mut Arena, input: &dyn Input, node: NodeId, axis: Axis) {
        if !input.keeps(arena, node, axis) {
            return;
        }
        match arena.get(node).clone() {
            Item::Card(card) => {
                if card.fixed || card.size(axis).is_none() {
                    return;
                }
                // a drawn size JSON cannot carry is not kept: the card keeps the size it declares.
                if let Ok(drawn) = Finite::try_from(input.content(arena, node, axis))
                    && drawn.get() > 0.0
                    && let Item::Card(card) = arena.get_mut(node)
                {
                    card.set_size(axis, Some(drawn));
                }
            }
            Item::Box { inner, .. } => self.keep_drawn(arena, input, inner, axis),
            Item::Cut { kids, .. } => {
                for kid in kids {
                    self.keep_drawn(arena, input, kid.node, axis);
                }
            }
        }
    }

    /// The box whose inner node is `node`.
    fn box_around(&self, arena: &Arena, node: NodeId) -> Option<NodeId> {
        self.by_id
            .values()
            .copied()
            .find(|&id| matches!(arena.get(id), Item::Box { inner, .. } if *inner == node))
    }

    /// Puts `next` where `node` stands: in its cut, inside its box, or as the root.
    pub fn replace(&mut self, arena: &mut Arena, input: &dyn Input, node: NodeId, next: NodeId) {
        if let Some(&holder) = self.parent.get(&node) {
            let (axis, at) = (arena.axis(holder), arena.kid_index(holder, node));
            // A cut along the axis of its cut gives that cut its kids, so the tree stays canonical.
            if let Item::Cut {
                axis: inner,
                kids: joining,
            } = arena.get(next).clone()
                && inner == axis
            {
                let others: Vec<NodeId> = arena
                    .kids(holder)
                    .iter()
                    .map(|kid| kid.node)
                    .filter(|&kid| kid != node)
                    .collect();
                for kid in others {
                    self.keep_drawn(arena, input, kid, axis);
                }
                let share = arena.kids(holder)[at].share;
                let spliced: Vec<Kid> = joining
                    .iter()
                    .map(|kid| Kid {
                        share: share * kid.share,
                        node: kid.node,
                    })
                    .collect();
                arena.kids_mut(holder).splice(at..at + 1, spliced);
                for kid in &joining {
                    self.enter(arena, kid.node, Some(holder));
                }
                // Every kid of the one cut is drawn at the size it had: each takes its drawn size over theirs.
                let taking: Vec<NodeId> = arena.kids(holder).iter().map(|kid| kid.node).collect();
                let drawn: Vec<f64> = taking
                    .iter()
                    .map(|&kid| input.content(arena, kid, axis))
                    .collect();
                let total: f64 = drawn.iter().sum();
                let shared: f64 = arena.kids(holder).iter().map(|kid| kid.share).sum();
                if total > 0.0 && drawn.iter().all(|&size| size > 0.0) {
                    for (kid, size) in arena.kids_mut(holder).iter_mut().zip(drawn) {
                        kid.share = (size / total) * shared;
                    }
                }
                return;
            }
            arena.kids_mut(holder)[at].node = next;
            self.enter(arena, next, Some(holder));
            return;
        }
        if let Some(around) = self.box_around(arena, node) {
            if let Item::Box { inner, .. } = arena.get_mut(around) {
                *inner = next;
            }
            self.enter(arena, next, None);
            return;
        }
        self.root = next;
        self.enter(arena, next, None);
    }
}

/// The ids of the cards and boxes of a node in its own tree, without the members inside its boxes.
pub fn members(arena: &Arena, node: NodeId) -> Vec<String> {
    match arena.get(node) {
        Item::Card(card) => vec![card.id.clone()],
        Item::Box { id, .. } => vec![id.clone()],
        Item::Cut { kids, .. } => kids
            .iter()
            .flat_map(|kid| members(arena, kid.node))
            .collect(),
    }
}

/// The target of an insert: a node, or the neighbouring kids `first` to `last` of a cut.
enum Target {
    Node(NodeId),
    Run {
        holder: NodeId,
        first: usize,
        last: usize,
    },
}

/// The target of an insert toward an axis: the node of one member, or the neighbouring kids of one cut that hold
/// exactly the members. A run is the target itself along its cut; across it, the run becomes a cut of its own.
fn target_of(
    arena: &mut Arena,
    index: &mut Index,
    list: &[String],
    axis: Axis,
) -> Result<Target, String> {
    let mut hits = Vec::new();
    for (i, id) in list.iter().enumerate() {
        let Some(&hit) = index.by_id.get(id) else {
            return Err(format!("card {id} is not a member of the layout"));
        };
        if list[..i].contains(id) {
            return Err(format!("card {id} is named twice in the target"));
        }
        hits.push(hit);
    }
    if list.len() == 1 {
        return Ok(Target::Node(hits[0]));
    }
    let refused = || format!("cards {} are not neighbours of one cut", list.join(", "));
    let wanted: std::collections::HashSet<&String> = list.iter().collect();
    let mut holder = None;
    let mut at = index.parent.get(&hits[0]).copied();
    while let Some(cut) = at {
        if members(arena, cut)
            .iter()
            .filter(|id| wanted.contains(id))
            .count()
            == wanted.len()
        {
            holder = Some(cut);
            break;
        }
        at = index.parent.get(&cut).copied();
    }
    let Some(level) = holder else {
        return Err(refused());
    };
    let kids = arena.kids(level).clone();
    let touched: Vec<usize> = kids
        .iter()
        .enumerate()
        .filter(|(_, kid)| {
            members(arena, kid.node)
                .iter()
                .any(|id| wanted.contains(id))
        })
        .map(|(i, _)| i)
        .collect();
    let (first, last) = (touched[0], touched[touched.len() - 1]);
    let span = &kids[first..=last];
    let held: Vec<String> = span
        .iter()
        .flat_map(|kid| members(arena, kid.node))
        .collect();
    if held.len() != wanted.len() || !held.iter().all(|id| wanted.contains(id)) {
        return Err(refused());
    }
    if first == 0 && last == kids.len() - 1 {
        return Ok(Target::Node(level));
    }
    let level_axis = arena.axis(level);
    if level_axis == axis {
        return Ok(Target::Run {
            holder: level,
            first,
            last,
        });
    }
    let total: f64 = span.iter().map(|kid| kid.share).sum();
    let sub = arena.add(Item::Cut {
        axis: level_axis,
        kids: span
            .iter()
            .map(|kid| Kid {
                share: kid.share / total,
                node: kid.node,
            })
            .collect(),
    });
    arena.kids_mut(level).splice(
        first..=last,
        [Kid {
            share: total,
            node: sub,
        }],
    );
    index.enter(arena, sub, Some(level));
    Ok(Target::Node(sub))
}

/// The kids of a cut that take a fraction: the kids that keep no size of their own on its axis.
fn sharing(arena: &Arena, input: &dyn Input, cut: NodeId) -> Vec<usize> {
    let axis = arena.axis(cut);
    arena
        .kids(cut)
        .iter()
        .enumerate()
        .filter(|(_, kid)| !input.keeps(arena, kid.node, axis))
        .map(|(i, _)| i)
        .collect()
}

fn is_even(arena: &Arena, input: &dyn Input, cut: NodeId) -> bool {
    let shares: Vec<f64> = sharing(arena, input, cut)
        .into_iter()
        .map(|i| arena.kids(cut)[i].share)
        .collect();
    shares.iter().all(|share| (share - shares[0]).abs() <= EVEN)
}

fn normalize(arena: &mut Arena, cut: NodeId) {
    let total: f64 = arena.kids(cut).iter().map(|kid| kid.share).sum();
    for kid in arena.kids_mut(cut) {
        kid.share /= total;
    }
}

/// Adds the node `coming` into the cut `into` at `at`, paid by the kids at `payers`.
fn insert_into(
    arena: &mut Arena,
    input: &dyn Input,
    into: NodeId,
    at: usize,
    payers: &[usize],
    coming: NodeId,
) -> Result<(), String> {
    let axis = arena.axis(into);
    let shares = sharing(arena, input, into);
    let paying: Vec<usize> = payers
        .iter()
        .copied()
        .filter(|&i| !input.keeps(arena, arena.kids(into)[i].node, axis))
        .collect();
    let even = is_even(arena, input, into) || paying.is_empty();
    let count = arena.kids(into).len();
    let share_of = |arena: &Arena, i: usize| arena.kids(into)[i].share;
    let fresh;
    if input.keeps(arena, coming, axis) {
        let sum: f64 = shares.iter().map(|&i| share_of(arena, i)).sum();
        fresh = if sum > 0.0 && !shares.is_empty() {
            sum / (shares.len() as f64 + 1.0)
        } else {
            1.0 / (count as f64 + 1.0)
        };
        if !even {
            let drawn: Vec<f64> = shares
                .iter()
                .map(|&i| input.content(arena, arena.kids(into)[i].node, axis))
                .collect();
            let paid: f64 = paying
                .iter()
                .map(|&i| input.content(arena, arena.kids(into)[i].node, axis))
                .sum();
            let owed = input.content(arena, coming, axis) + input.corridor(axis);
            if paid <= owed {
                return Err(format!(
                    "the kids beside the node cannot give {} px",
                    owed.round()
                ));
            }
            let next: Vec<f64> = shares
                .iter()
                .zip(&drawn)
                .map(|(i, drawn)| {
                    if paying.contains(i) {
                        drawn * (1.0 - owed / paid)
                    } else {
                        *drawn
                    }
                })
                .collect();
            let total: f64 = next.iter().sum();
            for (&i, share) in shares.iter().zip(next) {
                arena.kids_mut(into)[i].share = share * sum / total;
            }
        }
    } else if even {
        let sum: f64 = shares.iter().map(|&i| share_of(arena, i)).sum();
        let k = shares.len() as f64;
        for &i in &shares {
            arena.kids_mut(into)[i].share *= k / (k + 1.0);
        }
        fresh = if !shares.is_empty() {
            sum / (k + 1.0)
        } else {
            1.0 / (count as f64 + 1.0)
        };
    } else {
        let paid: f64 = paying.iter().map(|&i| share_of(arena, i)).sum();
        for &i in &paying {
            arena.kids_mut(into)[i].share /= 2.0;
        }
        fresh = paid / 2.0;
    }
    arena.kids_mut(into).insert(
        at,
        Kid {
            share: fresh,
            node: coming,
        },
    );
    normalize(arena, into);
    Ok(())
}

/// Adds `coming` beside `target` toward `side`.
fn add_beside(
    arena: &mut Arena,
    index: &mut Index,
    input: &dyn Input,
    target: Target,
    side: Side,
    coming: NodeId,
) -> Result<(), String> {
    let axis = side.axis();
    let after = side.after();
    match target {
        Target::Run {
            holder,
            first,
            last,
        } => {
            let payers: Vec<usize> = (first..=last).collect();
            insert_into(
                arena,
                input,
                holder,
                if after { last + 1 } else { first },
                &payers,
                coming,
            )?;
            index.enter(arena, coming, Some(holder));
        }
        Target::Node(target) => {
            if let Item::Cut { axis: along, kids } = arena.get(target)
                && *along == axis
            {
                let count = kids.len();
                let payers: Vec<usize> = (0..count).collect();
                insert_into(
                    arena,
                    input,
                    target,
                    if after { count } else { 0 },
                    &payers,
                    coming,
                )?;
                index.enter(arena, coming, Some(target));
                return Ok(());
            }
            if let Some(&holder) = index.parent.get(&target)
                && arena.axis(holder) == axis
            {
                let at = arena.kid_index(holder, target);
                insert_into(arena, input, holder, at + usize::from(after), &[at], coming)?;
                index.enter(arena, coming, Some(holder));
                return Ok(());
            }
            let pair = if after {
                [target, coming]
            } else {
                [coming, target]
            };
            let wrap = arena.add(Item::Cut {
                axis,
                kids: pair.iter().map(|&node| Kid { share: 0.5, node }).collect(),
            });
            index.replace(arena, input, target, wrap);
        }
    }
    Ok(())
}

/// Takes the px size on `axis` from a card that fills a cut alone, which has no size of its own there.
fn alone(arena: &mut Arena, node: NodeId, axis: Axis) -> NodeId {
    if let Item::Card(card) = arena.get_mut(node) {
        card.set_size(axis, None);
    }
    node
}

/// The ids that a node brings: its own and those of its cards.
fn brought(node: &Node) -> Vec<String> {
    let mut ids = Vec::new();
    match node {
        Node::Card(card) => ids.push(card.id.clone()),
        Node::Box { id, .. } => ids.push(id.clone()),
        Node::Cut { .. } => {}
    }
    ids.extend(node.cards().into_iter().map(|card| card.id.clone()));
    ids
}

/// ADD: the tree with `node`, a new card or what `withdraw` returned, beside `target` toward `side`.
pub fn insert_node(
    arena: &mut Arena,
    root: NodeId,
    input: &dyn Input,
    target: &[String],
    side: &str,
    node: &Node,
) -> Result<NodeId, String> {
    let side = Side::parse(side).ok_or_else(|| unknown_side(side))?;
    if let Some(member) = brought(node).into_iter().find(|id| input.taken(id)) {
        return Err(format!("card {member} is a member of the layout"));
    }
    let mut index = Index::new(arena, root);
    let target = target_of(arena, &mut index, target, side.axis())?;
    let coming = arena.add_node(node);
    add_beside(arena, &mut index, input, target, side, coming)?;
    Ok(index.root)
}

/// ADD beside a node of the tree.
pub fn insert_beside(
    arena: &mut Arena,
    root: NodeId,
    input: &dyn Input,
    target: NodeId,
    side: Side,
    node: &Node,
) -> Result<NodeId, String> {
    let mut index = Index::new(arena, root);
    let coming = arena.add_node(node);
    add_beside(arena, &mut index, input, Target::Node(target), side, coming)?;
    Ok(index.root)
}

/// The group split: the tree with the box `box_id` and its `data` in the place of `target`, around a cut of two
/// halves along the axis of `side` that holds `target` and `node` toward `side`.
#[allow(clippy::too_many_arguments)]
pub fn group_node(
    arena: &mut Arena,
    root: NodeId,
    input: &dyn Input,
    target: &str,
    side: &str,
    node: &Node,
    box_id: &str,
    data: Option<serde_json::Value>,
) -> Result<NodeId, String> {
    let side = Side::parse(side).ok_or_else(|| unknown_side(side))?;
    let mut ids = vec![box_id.to_string()];
    ids.extend(brought(node));
    if let Some(member) = ids.into_iter().find(|id| input.taken(id)) {
        return Err(format!("card {member} is a member of the layout"));
    }
    let mut index = Index::new(arena, root);
    let Some(&at) = index.by_id.get(target) else {
        return Err(format!("card {target} is not a member of the layout"));
    };
    let fresh = arena.add_node(node);
    let pair = if side.after() {
        [at, fresh]
    } else {
        [fresh, at]
    };
    let inner = arena.add(Item::Cut {
        axis: side.axis(),
        kids: pair.iter().map(|&node| Kid { share: 0.5, node }).collect(),
    });
    let wrapped = arena.add(Item::Box {
        id: box_id.to_string(),
        data,
        inner,
    });
    index.replace(arena, input, at, wrapped);
    Ok(index.root)
}

/// The wrap: the tree with the box `box_id` and its `data` in the place of `target`, with its fraction, around
/// `target` alone.
pub fn wrap_node(
    arena: &mut Arena,
    root: NodeId,
    input: &dyn Input,
    target: &str,
    box_id: &str,
    data: Option<serde_json::Value>,
) -> Result<NodeId, String> {
    if input.taken(box_id) {
        return Err(format!("card {box_id} is a member of the layout"));
    }
    let mut index = Index::new(arena, root);
    let Some(&at) = index.by_id.get(target) else {
        return Err(format!("card {target} is not a member of the layout"));
    };
    let wrapped = arena.add(Item::Box {
        id: box_id.to_string(),
        data,
        inner: at,
    });
    index.replace(arena, input, at, wrapped);
    Ok(index.root)
}

/// The inverse of the group split: the tree with the inner node of the box `id` in its place.
pub fn unwrap_node(arena: &mut Arena, root: NodeId, input: &dyn Input, id: &str) -> NodeId {
    let mut index = Index::new(arena, root);
    let node = index.by_id[id];
    let Item::Box { inner, .. } = arena.get(node) else {
        return root;
    };
    let inner = *inner;
    index.replace(arena, input, node, inner);
    index.root
}

/// REMOVE: the tree without the card or the box `id`, and the node that left.
pub fn withdraw_node(
    arena: &mut Arena,
    root: NodeId,
    id: &str,
    cards: &[(String, bool)],
    input: &dyn Input,
) -> Result<(NodeId, NodeId), String> {
    let mut index = Index::new(arena, root);
    let Some(&node) = index.by_id.get(id) else {
        return Err(format!("card {id} is not a member of the layout"));
    };
    if let Item::Card(card) = arena.get(node)
        && card.fixed
    {
        return Err(format!("card {id} is fixed and does not leave"));
    }
    let holder = index.parent.get(&node).copied();
    let gone: Vec<String> = match arena.get(node) {
        Item::Box { .. } => arena
            .to_node(node)
            .cards()
            .iter()
            .map(|card| card.id.clone())
            .collect(),
        _ => vec![id.to_string()],
    };
    let Some(holder) = holder.filter(|_| {
        !cards
            .iter()
            .all(|(card, fixed)| *fixed || gone.contains(card))
    }) else {
        return Err(format!("card {id} is the last card of the layout"));
    };
    let axis = arena.axis(holder);
    let i = arena.kid_index(holder, node);
    let share = arena.kids(holder)[i].share;
    arena.kids_mut(holder).remove(i);
    let taking: Vec<usize> = arena
        .kids(holder)
        .iter()
        .enumerate()
        .filter(|(_, kid)| !matches!(arena.get(kid.node), Item::Card(card) if card.fixed))
        .map(|(k, _)| k)
        .collect();
    if taking.is_empty() {
        return Err(format!(
            "card {id} leaves no card of its cut that takes its space"
        ));
    }
    let free: f64 = taking.iter().map(|&k| arena.kids(holder)[k].share).sum();
    for &k in &taking {
        arena.kids_mut(holder)[k].share *= (free + share) / free;
    }
    if arena.kids(holder).len() == 1 {
        let only = arena.kids(holder)[0].node;
        let only = alone(arena, only, axis);
        index.replace(arena, input, holder, only);
    }
    Ok((index.root, node))
}

/// Whether `target` and `side` name the vacated slot of the node `id`, a card or a box
/// ([vacated slot](../../../../docs/spec/groups.md#vacated-slot)).
pub fn vacates_node(arena: &Arena, root: NodeId, id: &str, target: &[String], side: &str) -> bool {
    if target.len() == 1 && target[0] == id {
        return true;
    }
    let list: Vec<&String> = target.iter().filter(|member| *member != id).collect();
    let index = Index::new(arena, root);
    let Some(&node) = index.by_id.get(id) else {
        return false;
    };
    let Some(&holder) = index.parent.get(&node) else {
        return false;
    };
    let kids = arena.kids(holder);
    let at = arena.kid_index(holder, node) as isize;
    let names = |k: isize| {
        if k < 0 || k as usize >= kids.len() {
            return false;
        }
        let held = members(arena, kids[k as usize].node);
        held.len() == list.len() && held.iter().zip(&list).all(|(a, b)| a == *b)
    };
    let (near, far) = match arena.axis(holder) {
        Axis::X => ("left", "right"),
        Axis::Y => ("top", "bottom"),
    };
    (side == far && names(at - 1)) || (side == near && names(at + 1))
}

/// The vacated slot of the node `id` as a target and a side ([idempotency](../../../../docs/spec/groups.md#idempotency)).
pub fn vacated_slot_of(arena: &Arena, root: NodeId, id: &str) -> (Vec<String>, &'static str) {
    let index = Index::new(arena, root);
    let holder = index
        .by_id
        .get(id)
        .and_then(|node| index.parent.get(node).map(|holder| (*node, *holder)));
    let Some((node, holder)) = holder else {
        return (vec![id.to_string()], "right");
    };
    let kids = arena.kids(holder);
    let at = arena.kid_index(holder, node) as isize;
    let kid = |k: isize| {
        k >= 0
            && (k as usize) < kids.len()
            && !matches!(arena.get(kids[k as usize].node), Item::Card(card) if card.fixed)
    };
    let named = |k: isize| members(arena, kids[k as usize].node);
    let (near, far) = match arena.axis(holder) {
        Axis::X => ("left", "right"),
        Axis::Y => ("top", "bottom"),
    };
    if kid(at - 1) {
        return (named(at - 1), far);
    }
    if kid(at + 1) {
        return (named(at + 1), near);
    }
    (vec![id.to_string()], "right")
}

/// The place where a node stands: a kid of a cut, the inner node of a box, or the root.
enum Place {
    Kid(NodeId, usize),
    Inner(NodeId),
    Root,
}

fn place_of(arena: &Arena, index: &Index, node: NodeId) -> Place {
    if let Some(&holder) = index.parent.get(&node) {
        return Place::Kid(holder, arena.kid_index(holder, node));
    }
    match index.box_around(arena, node) {
        Some(around) => Place::Inner(around),
        None => Place::Root,
    }
}

fn put(arena: &mut Arena, root: &mut NodeId, place: &Place, next: NodeId) {
    match place {
        Place::Kid(holder, at) => arena.kids_mut(*holder)[*at].node = next,
        Place::Inner(around) => {
            if let Item::Box { inner, .. } = arena.get_mut(*around) {
                *inner = next;
            }
        }
        Place::Root => *root = next,
    }
}

/// EXCHANGE: the tree with the node `a` where the node `b` stands and `b` where `a` stood; each place keeps the
/// size it is drawn at.
pub fn exchange_nodes(
    arena: &mut Arena,
    root: NodeId,
    input: &dyn Input,
    a: &str,
    b: &str,
) -> Result<NodeId, String> {
    let index = Index::new(arena, root);
    let mut found = [0; 2];
    for (k, id) in [a, b].iter().enumerate() {
        let Some(&node) = index.by_id.get(*id) else {
            return Err(format!("card {id} is not a member of the layout"));
        };
        if let Item::Card(card) = arena.get(node)
            && card.fixed
        {
            return Err(format!("card {id} is fixed and does not leave"));
        }
        found[k] = node;
    }
    let [na, nb] = found;
    let holds = |outer: NodeId, id: &str| members_deep(arena, outer).iter().any(|m| m == id);
    if holds(na, b) || holds(nb, a) {
        return Err(format!(
            "card {a} and card {b} hold one another and do not exchange"
        ));
    }
    let mut holders: Vec<NodeId> = Vec::new();
    for node in [na, nb] {
        if let Some(&holder) = index.parent.get(&node)
            && !holders.contains(&holder)
        {
            holders.push(holder);
        }
    }
    let sizes: Vec<Vec<f64>> = holders
        .iter()
        .map(|&holder| {
            let axis = arena.axis(holder);
            arena
                .kids(holder)
                .iter()
                .map(|kid| {
                    input.content(arena, kid.node, axis)
                        + if input.keeps(arena, kid.node, axis) {
                            0.0
                        } else {
                            input.frame(arena, kid.node, axis)
                        }
                })
                .collect()
        })
        .collect();
    let put_a = place_of(arena, &index, na);
    let put_b = place_of(arena, &index, nb);
    let mut root = root;
    put(arena, &mut root, &put_a, nb);
    put(arena, &mut root, &put_b, na);
    for (holder, sizes) in holders.iter().zip(&sizes) {
        share_places(arena, input, *holder, sizes);
    }
    match (arena.get(na).clone(), arena.get(nb).clone()) {
        (Item::Card(ca), Item::Card(cb)) => {
            if let Item::Card(card) = arena.get_mut(na) {
                card.width = cb.width;
                card.height = cb.height;
            }
            if let Item::Card(card) = arena.get_mut(nb) {
                card.width = ca.width;
                card.height = ca.height;
            }
        }
        (Item::Card(_), _) => {
            if let Item::Card(card) = arena.get_mut(na) {
                card.width = None;
                card.height = None;
            }
        }
        (_, Item::Card(_)) => {
            if let Item::Card(card) = arena.get_mut(nb) {
                card.width = None;
                card.height = None;
            }
        }
        _ => {}
    }
    Ok(root)
}

/// The ids of every card and box of a node, through its boxes.
fn members_deep(arena: &Arena, node: NodeId) -> Vec<String> {
    match arena.get(node) {
        Item::Card(card) => vec![card.id.clone()],
        Item::Box { id, inner, .. } => {
            let mut ids = vec![id.clone()];
            ids.extend(members_deep(arena, *inner));
            ids
        }
        Item::Cut { kids, .. } => kids
            .iter()
            .flat_map(|kid| members_deep(arena, kid.node))
            .collect(),
    }
}

/// Gives each kid of the cut `holder` that takes a fraction the share that draws its place at the size of `sizes`,
/// its content that size less its own frames. A place too small for the frames of its node keeps the fractions.
fn share_places(arena: &mut Arena, input: &dyn Input, holder: NodeId, sizes: &[f64]) {
    let axis = arena.axis(holder);
    let taking: Vec<Option<f64>> = arena
        .kids(holder)
        .iter()
        .enumerate()
        .map(|(i, kid)| {
            if input.keeps(arena, kid.node, axis) {
                None
            } else {
                Some(sizes[i] - input.frame(arena, kid.node, axis))
            }
        })
        .collect();
    if taking
        .iter()
        .any(|want| matches!(want, Some(want) if *want <= 0.0))
    {
        return;
    }
    let total: f64 = taking.iter().flatten().sum();
    let shared: f64 = arena
        .kids(holder)
        .iter()
        .zip(&taking)
        .filter(|(_, want)| want.is_some())
        .map(|(kid, _)| kid.share)
        .sum();
    if total <= 0.0 {
        return;
    }
    for (kid, want) in arena.kids_mut(holder).iter_mut().zip(taking) {
        if let Some(want) = want {
            kid.share = (want / total) * shared;
        }
    }
}

/// WEIGH ([weights](../../../../packages/soksak/docs/layout.md#weights)): the kids of one cut that hold the ids of
/// `weights`, one id each, share the fractions they had in the ratio of their weights, and every other kid keeps its
/// fraction. Two or more ids, each with a finite weight above 0, are named; a kid that keeps its size takes no weight.
pub fn weigh_node(
    arena: &mut Arena,
    root: NodeId,
    input: &dyn Input,
    weights: &serde_json::Map<String, serde_json::Value>,
) -> Result<NodeId, String> {
    let mut ids: Vec<&String> = weights.keys().collect();
    ids.sort();
    if ids.len() < 2 {
        return Err("soksak: weigh takes two or more ids".to_string());
    }
    let mut numbers = Vec::new();
    for id in &ids {
        let value = &weights[id.as_str()];
        match value.as_f64() {
            Some(weight) if weight.is_finite() && weight > 0.0 => numbers.push(weight),
            _ => {
                return Err(format!(
                    "soksak: the weight of card {id} is {}; use a finite number above 0",
                    super::grid::value_text(value)
                ));
            }
        }
    }
    let index = Index::new(arena, root);
    let mut hits = Vec::new();
    for id in &ids {
        let Some(&hit) = index.by_id.get(id.as_str()) else {
            return Err(format!("card {id} is not a member of the layout"));
        };
        hits.push(hit);
    }
    let refused = || {
        let names: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
        format!("cards {} are not kids of one cut", names.join(", "))
    };
    let wanted: std::collections::HashSet<&String> = ids.iter().copied().collect();
    // The cut that holds every id is the lowest cut above the first whose members count all of them.
    let mut holder = None;
    let mut at = index.parent.get(&hits[0]).copied();
    while let Some(cut) = at {
        if members(arena, cut)
            .iter()
            .filter(|id| wanted.contains(id))
            .count()
            == wanted.len()
        {
            holder = Some(cut);
            break;
        }
        at = index.parent.get(&cut).copied();
    }
    let Some(cut) = holder else {
        return Err(refused());
    };
    let axis = arena.axis(cut);
    let kids = arena.kids(cut).clone();
    let mut places = Vec::new();
    for id in &ids {
        let Some(place) = kids
            .iter()
            .position(|kid| members(arena, kid.node).iter().any(|member| member == *id))
        else {
            return Err(refused());
        };
        if places.contains(&place) {
            return Err(refused());
        }
        places.push(place);
    }
    for (id, &place) in ids.iter().zip(&places) {
        if input.keeps(arena, kids[place].node, axis) {
            return Err(format!("card {id} keeps its size and takes no weight"));
        }
    }
    let total: f64 = places.iter().map(|&place| kids[place].share).sum();
    let sum: f64 = numbers.iter().sum();
    for (&place, weight) in places.iter().zip(&numbers) {
        arena.kids_mut(cut)[place].share = (total * weight) / sum;
    }
    Ok(root)
}

/// Even: the tree with equal fractions for the kids of every cut that take one.
pub fn even_cuts(arena: &mut Arena, root: NodeId, input: &dyn Input) {
    match arena.get(root).clone() {
        Item::Box { inner, .. } => even_cuts(arena, inner, input),
        Item::Card(_) => {}
        Item::Cut { kids, .. } => {
            let shares = sharing(arena, input, root);
            let sum: f64 = shares.iter().map(|&i| arena.kids(root)[i].share).sum();
            let count = shares.len() as f64;
            for &i in &shares {
                arena.kids_mut(root)[i].share = sum / count;
            }
            for kid in kids {
                even_cuts(arena, kid.node, input);
            }
        }
    }
}
