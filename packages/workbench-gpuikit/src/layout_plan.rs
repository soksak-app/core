//! The plan and the apply of a whole arrangement of the shown space ([planning an arrangement](../../../docs/spec/cli.md#planning-an-arrangement)):
//! `core.layout.plan` answers whether a tree of splits, groups and cards, or the most even grid of a count of cards, can be built in
//! the plane of the active space and what it would be, and `core.layout.apply` builds it in one command. The plan builds the
//! arrangement on a copy of the stored layout with the content cards of the space replaced by the tree and every cut evened, the
//! `even` of the layout library, and reads the drawn rectangle of each card; the apply builds the same layout with the identifiers
//! that the plan resolved, so it draws the frames of its plan. A tab of the window reports no unsaved changes, since the window
//! shows no surface of a tab, so `close: true` closes every tab of the plane that the tree does not hold.

use std::collections::{HashMap, HashSet};

use gpui_kit::{Bounds, Pixels};
use serde_json::{Map, Value, json};

use crate::{
    card_commands::{card_data_of, same_json},
    cards::layout_tree,
    layout::{
        card_data,
        grid::Grid,
        groups::{GROUP_NAME_LIMIT, GroupTree, box_in, card_number, group_name, level_ids},
        outline::Rect,
        state::{Axis, Card, Node, read_state},
        tree::is_place,
    },
    placement::{declared_overlay, service_id},
    shell::Model,
};

/// PLAN_COMMANDS are the commands that [Model::plan_command] runs.
pub const PLAN_COMMANDS: [&str; 2] = ["core.layout.plan", "core.layout.apply"];

/// EDGE is the part of the extent of the plane within which two edges are one edge in reading order.
const EDGE: f64 = 1e-6;

/// Entry is an entry of a card of a tree: an existing tab by its id, or a tab of a plugin with its checked params, null for none.
#[derive(Clone, Debug)]
enum Entry {
    Tab(String),
    New { plugin: String, params: Value },
}

/// Shape is a node of a tree: a split of at least two children along an axis, a group of a split with its name, or a card of its
/// entries with the index of the active one. Each holds the weight of the request, None without one, which gives a child of a split
/// its share of the split in the ratio of the weights of its children
/// ([planning an arrangement](../../../docs/spec/cli.md#planning-an-arrangement)).
#[derive(Clone, Debug)]
enum Shape {
    Split {
        axis: Axis,
        children: Vec<Shape>,
        weight: Option<f64>,
    },
    Group {
        name: Option<String>,
        tree: Box<Shape>,
        weight: Option<f64>,
    },
    Card {
        entries: Vec<Entry>,
        active: usize,
        weight: Option<f64>,
    },
}

impl Shape {
    /// weight returns the weight of the shape; default: a node without a weight has the weight 1, so the children of a split without
    /// weights take equal shares.
    fn weight(&self) -> f64 {
        match self {
            Shape::Split { weight, .. }
            | Shape::Group { weight, .. }
            | Shape::Card { weight, .. } => {
                // default: a node without a weight has the weight 1.
                weight.unwrap_or(1.)
            }
        }
    }

    /// shares returns the inverse of the share of the plane along each axis for every card of the shape in the order of the tree: a
    /// split multiplies it for each child along its own axis by the sum of the weights of its children over the weight of that child,
    /// the number of its children for equal weights; a group takes the share of its tree.
    fn shares(&self, along: (f64, f64)) -> Vec<(f64, f64)> {
        match self {
            Shape::Card { .. } => vec![along],
            Shape::Group { tree, .. } => tree.shares(along),
            Shape::Split { axis, children, .. } => {
                let total: f64 = children.iter().map(Shape::weight).sum();
                children
                    .iter()
                    .flat_map(|child| {
                        let factor = total / child.weight();
                        child.shares(match axis {
                            Axis::X => (along.0 * factor, along.1),
                            Axis::Y => (along.0, along.1 * factor),
                        })
                    })
                    .collect()
            }
        }
    }

    /// cards returns the cards of the shape in the order of the tree.
    fn cards(&self) -> Vec<(&Vec<Entry>, usize)> {
        match self {
            Shape::Split { children, .. } => children.iter().flat_map(Shape::cards).collect(),
            Shape::Group { tree, .. } => tree.cards(),
            Shape::Card {
                entries, active, ..
            } => vec![(entries, *active)],
        }
    }

    /// entries_mut returns the entries of the cards of the shape in the order of the tree.
    fn entries_mut(&mut self) -> Vec<&mut Vec<Entry>> {
        match self {
            Shape::Split { children, .. } => {
                children.iter_mut().flat_map(Shape::entries_mut).collect()
            }
            Shape::Group { tree, .. } => tree.entries_mut(),
            Shape::Card { entries, .. } => vec![entries],
        }
    }

    /// groups returns, for each group of the shape in the order of the tree, the indices of its cards in the order of the tree and
    /// the number of groups that hold it.
    fn groups(&self) -> Vec<(Vec<usize>, usize)> {
        fn visit(
            shape: &Shape,
            depth: usize,
            next: &mut usize,
            out: &mut Vec<(Vec<usize>, usize)>,
        ) -> Vec<usize> {
            match shape {
                Shape::Card { .. } => {
                    *next += 1;
                    vec![*next - 1]
                }
                Shape::Split { children, .. } => children
                    .iter()
                    .flat_map(|child| visit(child, depth, next, out))
                    .collect(),
                Shape::Group { tree, .. } => {
                    let at = out.len();
                    out.push((Vec::new(), depth));
                    let inside = visit(tree, depth + 1, next, out);
                    out[at].0 = inside.clone();
                    inside
                }
            }
        }
        let mut out = Vec::new();
        visit(self, 0, &mut 0, &mut out);
        out
    }
}

/// read_weight reads the weight of the node of a request tree at path, None without one; a weight that is no finite number above 0 is
/// refused.
fn read_weight(node: &serde_json::Map<String, Value>, path: &str) -> Result<Option<f64>, String> {
    match node.get("weight") {
        None => Ok(None),
        Some(weight) => match weight.as_f64() {
            Some(weight) if weight.is_finite() && weight > 0. => Ok(Some(weight)),
            _ => Err(format!("tree{path}.weight must be a finite number above 0")),
        },
    }
}

/// read_shape reads the tree of a request, whose node at path is value, and refuses a node of another form with the reason of a plan.
fn read_shape(value: &Value, path: &str) -> Result<Shape, String> {
    let node = value
        .as_object()
        .ok_or_else(|| format!("tree node {value} is not an object"))?;
    let weight = read_weight(node, path)?;
    if let Some(direction) = node.get("direction") {
        let axis = match direction.as_str() {
            Some("row") => Axis::X,
            Some("column") => Axis::Y,
            _ => return Err(format!("tree.direction must be row or column: {direction}")),
        };
        let children = node
            .get("children")
            .and_then(Value::as_array)
            .filter(|children| children.len() >= 2)
            .ok_or("tree.children must hold at least two nodes")?;
        let children = children
            .iter()
            .enumerate()
            .map(|(index, child)| read_shape(child, &format!("{path}.children[{index}]")))
            .collect::<Result<Vec<_>, _>>()?;
        if children
            .iter()
            .any(|child| matches!(child, Shape::Split { axis: inner, .. } if *inner == axis))
        {
            return Err("tree.children holds a split of the direction of its split".to_string());
        }
        return Ok(Shape::Split {
            axis,
            children,
            weight,
        });
    }
    if let Some(group) = node.get("group") {
        let group = group
            .as_object()
            .ok_or_else(|| format!("tree.group must be an object: {group}"))?;
        let name = match group.get("name") {
            None => None,
            Some(Value::String(name)) => Some(group_name(name)?),
            Some(other) => {
                return Err(format!(
                    "group name must be 1 to {GROUP_NAME_LIMIT} characters: {other}"
                ));
            }
        };
        // default: a plan without tree reads the tree null, which the shape reader refuses.
        let inner = node.get("tree").unwrap_or(&Value::Null);
        let tree = read_shape(inner, &format!("{path}.tree"))?;
        if !matches!(tree, Shape::Split { .. }) {
            return Err("a group of the tree holds at least two cards".to_string());
        }
        return Ok(Shape::Group {
            name,
            tree: Box::new(tree),
            weight,
        });
    }
    let tabs = node
        .get("tabs")
        .and_then(Value::as_array)
        .filter(|tabs| !tabs.is_empty())
        .ok_or_else(|| format!("tree node {value} is no split {{direction, children}}, group {{group, tree}} or card {{tabs}}"))?;
    let entries = tabs
        .iter()
        .map(|entry| match (entry.get("tab"), entry.get("plugin")) {
            (Some(Value::String(tab)), None) => Ok(Entry::Tab(tab.clone())),
            (None, Some(Value::String(plugin))) => Ok(Entry::New {
                plugin: plugin.clone(),
                // default: a new entry without params has the params null.
                params: entry.get("params").cloned().unwrap_or(Value::Null),
            }),
            _ => Err(format!(
                "tree.tabs entry {entry} is no {{tab}} or {{plugin, params}}"
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let active = match node.get("active") {
        None => 0,
        Some(active) => active
            .as_u64()
            .map(|active| active as usize)
            .filter(|active| *active < entries.len())
            .ok_or_else(|| format!("tree.active {active} is not the index of an entry"))?,
    };
    Ok(Shape::Card {
        entries,
        active,
        weight,
    })
}

/// grid_shape returns the shape of a grid of the rows of cards, each row of its count of cards: a grid of one row is a split row of
/// its cards, a grid of more rows a split column of its rows, and a row of one card is that card.
fn grid_shape(rows: &[usize], mut card: impl FnMut() -> Shape) -> Shape {
    let mut lines: Vec<Shape> = rows
        .iter()
        .map(|count| {
            let mut cards: Vec<Shape> = (0..*count).map(|_| card()).collect();
            match cards.len() {
                1 => cards.remove(0),
                _ => Shape::Split {
                    axis: Axis::X,
                    children: cards,
                    weight: None,
                },
            }
        })
        .collect();
    match lines.len() {
        1 => lines.remove(0),
        _ => Shape::Split {
            axis: Axis::Y,
            children: lines,
            weight: None,
        },
    }
}

/// even_rows returns the rows of count cards in r rows: count / r rounded down or up, the larger rows first.
fn even_rows(count: usize, r: usize) -> Vec<usize> {
    (0..r)
        .map(|row| count / r + usize::from(row < count % r))
        .collect()
}

/// Space is the plane of the shown space that a plan reads: its stored layout and tree, the drawn plane, its content cards in
/// reading order with their tabs, and the sizes of its grid. A plan of one group card reads that group card as its plane: its cards
/// are those inside it, and `scope` names it.
struct Space {
    layout: Value,
    tree: GroupTree,
    origin: (f64, f64),
    gap: f32,
    plane: gpui_kit::Size<Pixels>,
    cards: Vec<(String, Vec<Value>)>,
    scope: Option<Scope>,
    /// every holds the plugin of each tab of every content card of the space, by the tab id.
    every: HashMap<String, String>,
}

/// Scope is the group card of a request with `group` ([a group of the plane](../../../docs/spec/cli.md#a-group-of-the-plane)):
/// `group`, a group card of the shown space, or None for a new group card in the place of the content card `place`; `name`, its
/// name; and `size`, the drawn size of that group card or card, the plane of the plan.
#[derive(Clone)]
struct Scope {
    group: Option<String>,
    place: Option<String>,
    name: String,
    size: (f64, f64),
    /// owner is the owner of the group card `group` after the request, the requested or the recorded one; a group card with an owner
    /// may hold one card ([owned groups](../../../docs/spec/groups.md#owned-groups)).
    owner: Option<String>,
}

impl Space {
    /// tabs returns the tabs of the plane in reading order with the card that holds each.
    fn tabs(&self) -> Vec<(&str, &Value)> {
        self.cards
            .iter()
            .flat_map(|(card, tabs)| tabs.iter().map(move |tab| (card.as_str(), tab)))
            .collect()
    }

    fn minimum(&self) -> (f64, f64) {
        (self.tree.grid().min_width(), self.tree.grid().min_height())
    }

    fn size(&self) -> (f64, f64) {
        match &self.scope {
            Some(scope) => scope.size,
            None => (self.tree.grid().width(), self.tree.grid().height()),
        }
    }

    /// inside returns the part of the group path of a card that lies inside the group card of the scope: the whole path without a
    /// scope, the groups strictly inside the group card of the scope, and none for a new group card, which holds no group card yet.
    fn inside(&self, path: Vec<String>) -> Vec<String> {
        match &self.scope {
            None => path,
            Some(Scope {
                group: Some(group), ..
            }) => match path.iter().position(|held| held == group) {
                Some(at) => path[at + 1..].to_vec(),
                None => Vec::new(),
            },
            Some(_) => Vec::new(),
        }
    }

    /// outside returns the refusal of an entry {tab} that names no tab of the plane.
    fn outside(&self, id: &str) -> String {
        match &self.scope {
            Some(scope) if self.every.contains_key(id) => match (&scope.group, &scope.place) {
                (Some(group), _) => format!("tab {id} is not a tab of the group {group}"),
                (None, place) => format!(
                    "tab {id} is not a tab of card {}",
                    // default: a scope without a group card names the card of its new group card.
                    place.as_deref().unwrap_or_default()
                ),
            },
            _ => format!("tab {id} is not a tab of the active space"),
        }
    }
}

/// Built is an arrangement on the plane: the tree of its stored layout and the ids of the cards of its shape in the order of the
/// shape.
struct Built {
    tree: GroupTree,
    cards: Vec<String>,
    /// groups holds the ids of the group cards of the shape in the order of the tree, the group card of a scope first.
    groups: Vec<String>,
}

impl Built {
    /// rects returns the drawn rectangle of each card of the shape in the order of the shape.
    fn rects(&self) -> Vec<Rect> {
        self.cards
            .iter()
            .map(|id| {
                // default: a card that the tree does not draw has an empty rectangle.
                self.tree.rect(id).unwrap_or(Rect {
                    x: 0.,
                    y: 0.,
                    w: 0.,
                    h: 0.,
                })
            })
            .collect()
    }
}

/// Ids gives the ids of the cards and the group cards of a built shape: the card that a card of the shape keeps, or a new id.
#[derive(Default)]
struct Ids {
    cards: Vec<Option<String>>,
    groups: Vec<Option<String>>,
    last: u64,
}

impl Ids {
    /// fresh returns the ids of a plan, in which every card and group card takes a new id after the `lastCard` of layout.
    fn fresh(layout: &Value) -> Self {
        Self {
            last: last_card(layout),
            ..Self::default()
        }
    }

    /// kept returns the ids of an apply of resolved: each kept card and group card keeps its id, the new cards take the ids after
    /// the `lastCard` of layout in the order of the tree, as page and mygo issue them (docs/spec/cases/group-apply.json), and then
    /// the new group cards in the order of the tree.
    fn kept(layout: &Value, resolved: &Resolved) -> Self {
        let mut ids = Self {
            cards: resolved.cards.clone(),
            groups: resolved.groups.clone(),
            last: last_card(layout),
        };
        for at in 0..ids.cards.len() {
            if ids.cards[at].is_none() {
                ids.cards[at] = Some(ids.issue());
            }
        }
        for at in 0..ids.groups.len() {
            if ids.groups[at].is_none() {
                ids.groups[at] = Some(ids.issue());
            }
        }
        ids
    }

    fn issue(&mut self) -> String {
        self.last += 1;
        format!("card-{}", self.last)
    }
}

/// Resolved is a tree whose entries are resolved against the plane: for each card of the shape in the order of the shape its
/// entries, the tab that each existing entry names or takes, and the card that it keeps; for each group the group card that it
/// keeps and its name; the tabs of the plane that it keeps at the end of its first card or closes; and the reading order of its cards.
struct Resolved {
    shape: Shape,
    tabs: Vec<Vec<Option<String>>>,
    cards: Vec<Option<String>>,
    groups: Vec<Option<String>>,
    names: Vec<String>,
    kept: Vec<String>,
    closed: Vec<String>,
    order: Vec<usize>,
}

/// Plan is the answer of a plan: whether it is feasible, its resolved tree when its tree resolves, the rectangle of each card of the
/// shape in the order of the shape, the reason and the plane that it needs, and the proposal.
struct Plan {
    resolved: Option<Resolved>,
    rects: Option<Vec<Rect>>,
    reason: Option<String>,
    needed: Option<(f64, f64)>,
    proposal: Value,
}

impl Model {
    /// plan_command runs `core.layout.plan` or `core.layout.apply` with params on the shown space, whose plane the last frame drew at
    /// the bounds plane in the window.
    pub fn plan_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<Bounds<Pixels>>,
        caller: &Value,
    ) -> Result<Value, String> {
        // default: a plan without the member close runs as close false.
        let close = params["close"].as_bool().unwrap_or(false);
        owner_value(params)?;
        let mut space = self.plan_space(plane, params.get("group"))?;
        let owner = self.request_owner(params, &space, caller)?;
        // A group card that is owned after the request may hold one card: a group card of the space with the requested or the
        // recorded owner, or a new group card with the requested owner
        // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
        if let Some(scope) = space.scope.as_mut() {
            scope.owner = owner.clone().or_else(|| {
                scope
                    .group
                    .as_deref()
                    .and_then(|group| self.group_owner(group))
            });
        }
        match command {
            "core.layout.plan" => {
                let shape = request_shape(self, &space, params);
                let shape = match shape {
                    Ok(shape) => shape,
                    Err(Refusal::Command(error)) => return Err(error),
                    Err(Refusal::Plan(reason)) => return Ok(refused_answer(&space, &reason)),
                };
                let plan = self.plan(&space, shape, close, true);
                Ok(plan_answer(&space, &plan))
            }
            "core.layout.apply" => {
                // default: an apply without tree reads the tree null, which the shape reader refuses.
                let tree = params.get("tree").unwrap_or(&Value::Null);
                let shape = self.checked_shape(&space, tree)?;
                let plan = self.plan(&space, shape, close, false);
                if let Some(reason) = plan.reason {
                    return Err(reason);
                }
                let resolved = plan.resolved.ok_or("a feasible plan resolves its tree")?;
                // An apply answers at once and cannot wait for the question of a modified tab, so a tab that it would close with
                // changes that are not saved fails it ([planning an arrangement](../../../docs/spec/cli.md#planning-an-arrangement)).
                if let Some(tab) = resolved
                    .closed
                    .iter()
                    .find(|tab| self.modified.contains(tab.as_str()))
                {
                    return Err(format!("tab {tab} has changes that are not saved"));
                }
                self.apply(&space, resolved, plane, owner.as_deref())
            }
            _ => Err(format!("{command} is no plan command")),
        }
    }

    /// plan_space reads the shown space on the plane of the bounds plane, and refuses a window that shows no plane. With group, the
    /// member `group` of a request, the plane is that group card, or the card in whose place a new group card is made.
    fn plan_space(
        &self,
        plane: Option<Bounds<Pixels>>,
        group: Option<&Value>,
    ) -> Result<Space, String> {
        let bounds = plane.ok_or("no project is shown")?;
        let tree = self.plane_tree(Some(bounds.size))?;
        let layout = self
            .opened()
            .and_then(|project| project.active_space())
            .map(|space| space["layout"].clone())
            .ok_or("no project is shown")?;
        let gap = self.look()?.ok_or("no project is shown")?.gap;
        let scope = self.plan_scope(&tree, group)?;
        let every: HashMap<String, String> = tree
            .cards()
            .iter()
            .filter(|id| !tree.is_group(id) && !is_place(id))
            .flat_map(|id| card_data::tabs_of(&card_data_of(&tree, id)))
            .filter_map(|tab| {
                let id = tab["id"].as_str()?.to_string();
                Some((id, tab["plugin"].as_str()?.to_string()))
            })
            .collect();
        let held = |id: &str| match &scope {
            None => true,
            Some(Scope {
                group: Some(group), ..
            }) => tree
                .groups(id)
                .is_some_and(|path| path.iter().any(|held| held == group)),
            Some(scope) => scope.place.as_deref() == Some(id),
        };
        let content: Vec<String> = tree
            .cards()
            .into_iter()
            .filter(|id| !tree.is_group(id) && !is_place(id) && held(id))
            .collect();
        let rects: Vec<Rect> = content
            .iter()
            .map(|id| {
                // default: a card that the tree does not draw has an empty rectangle.
                tree.rect(id).unwrap_or(Rect {
                    x: 0.,
                    y: 0.,
                    w: 0.,
                    h: 0.,
                })
            })
            .collect();
        let extent = tree.grid().width().max(tree.grid().height());
        let cards = reading_order(&rects, extent)
            .into_iter()
            .map(|at| {
                (
                    content[at].clone(),
                    card_data::tabs_of(&card_data_of(&tree, &content[at])),
                )
            })
            .collect();
        let number = |pixels: Pixels| f64::from(f32::from(pixels));
        Ok(Space {
            layout,
            tree,
            origin: (number(bounds.origin.x), number(bounds.origin.y)),
            gap,
            plane: bounds.size,
            cards,
            scope,
            every,
        })
    }

    /// plan_scope reads the member `group` of a request: the identifier of a group card of tree, or {name, card} for a new group card
    /// in the place of the content card `card`; None without it. A card that a group card of that name holds at any depth names the
    /// nearest such group card, so a repeated request makes no second group card.
    fn plan_scope(&self, tree: &GroupTree, group: Option<&Value>) -> Result<Option<Scope>, String> {
        let Some(group) = group else {
            return Ok(None);
        };
        // default: a card or a group card that the tree does not draw has no size.
        let size = |id: &str| tree.rect(id).map_or((0., 0.), |rect| (rect.w, rect.h));
        if let Some(id) = group.as_str() {
            if !tree.is_group(id) {
                return Err(format!(
                    "group {id} is not a group card of the active space"
                ));
            }
            // default: a group card stores its name.
            let name = tree.name(id).unwrap_or_default();
            return Ok(Some(Scope {
                group: Some(id.to_string()),
                place: None,
                name,
                size: size(id),
                owner: None,
            }));
        }
        let form = || "group must be a group card identifier or {name, card}".to_string();
        let object = group.as_object().ok_or_else(form)?;
        let mut unknown: Vec<&String> = object
            .keys()
            .filter(|key| key.as_str() != "name" && key.as_str() != "card")
            .collect();
        unknown.sort();
        if let Some(key) = unknown.first() {
            return Err(format!("group has the unknown member {key}"));
        }
        let (Some(given), Some(card)) = (
            object.get("name"),
            object.get("card").and_then(Value::as_str),
        ) else {
            return Err(form());
        };
        let name = match given.as_str() {
            Some(text) => group_name(text)?,
            // A name that is no text has no characters.
            None => {
                return Err(format!(
                    "group name must be 1 to {GROUP_NAME_LIMIT} characters: "
                ));
            }
        };
        if tree.is_group(card) {
            return Err(format!(
                "card {card} is a group card; a new group card takes the place of a content card"
            ));
        }
        let place = self.layout_card(tree, card)?;
        // default: a card of the tree has a group path.
        let path = tree.groups(&place).unwrap_or_default();
        if let Some(held) = path
            .iter()
            .rev()
            .find(|held| tree.name(held).as_deref() == Some(name.as_str()))
        {
            return Ok(Some(Scope {
                group: Some(held.clone()),
                place: None,
                name,
                size: size(held),
                owner: None,
            }));
        }
        Ok(Some(Scope {
            group: None,
            size: size(&place),
            place: Some(place),
            name,
            owner: None,
        }))
    }

    /// checked_shape reads the tree of a request and checks its entries against the plane and the plugins: a refusal is the reason
    /// of its plan.
    fn checked_shape(&self, space: &Space, tree: &Value) -> Result<Shape, String> {
        if let Some(reason) = self.fullscreen_reason(space) {
            return Err(reason);
        }
        // The tree of a group holds its members, so it is a split, unless the group card is owned
        // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
        if space
            .scope
            .as_ref()
            .is_some_and(|scope| scope.owner.is_none())
            && tree.get("direction").is_none()
        {
            return Err("a group of the tree holds at least two cards".to_string());
        }
        let mut shape = read_shape(tree, "")?;
        let held: HashSet<&str> = space
            .tabs()
            .iter()
            .filter_map(|(_, tab)| tab["id"].as_str())
            .collect();
        let mut named = HashSet::new();
        for entries in shape.entries_mut() {
            for entry in entries.iter_mut() {
                match entry {
                    Entry::Tab(id) => {
                        if !held.contains(id.as_str()) {
                            return Err(space.outside(id));
                        }
                        if !named.insert(id.clone()) {
                            return Err(format!("tab {id} stands twice in the tree"));
                        }
                    }
                    Entry::New { plugin, params } => {
                        let checked = self.surface_plugin(plugin)?.tab_params(Some(&*params))?;
                        // default: a tab without params has the params null.
                        *params = checked.unwrap_or(Value::Null);
                    }
                }
            }
        }
        Ok(shape)
    }

    /// fullscreen_reason returns the reason of every plan while a card of the space is fullscreen.
    fn fullscreen_reason(&self, space: &Space) -> Option<String> {
        self.shown_fullscreen(&space.tree).map(|shown| {
            format!("the layout does not change while card {shown} is fullscreen; restore the arrangement first")
        })
    }

    /// plan plans shape on space: it builds the shape, resolves its entries in the reading order of its cards and judges every
    /// card by the minimum; with proposing it proposes the nearest arrangement that fits a plan that does not.
    fn plan(&self, space: &Space, shape: Shape, close: bool, proposing: bool) -> Plan {
        let built = build(space, &shape, &Ids::fresh(&space.layout), &[], &[], false);
        let built = match built {
            Ok(built) => built,
            Err(reason) => {
                return Plan {
                    resolved: None,
                    rects: None,
                    reason: Some(reason),
                    needed: None,
                    proposal: Value::Null,
                };
            }
        };
        let rects = built.rects();
        let (width, height) = space.size();
        let extent = width.max(height);
        let extended = rects.iter().all(|rect| rect.w > 0. && rect.h > 0.);
        let order = match extended {
            true => reading_order(&rects, extent),
            false => (0..rects.len()).collect(),
        };
        let resolved = resolve(space, shape, order, close);
        let (minimum_width, minimum_height) = space.minimum();
        let mut plan = Plan {
            resolved: None,
            rects: None,
            reason: None,
            needed: None,
            proposal: Value::Null,
        };
        if !extended {
            plan.reason = Some(format!(
                "the cards of the tree have no extent in the plane of {} × {} points",
                width.round(),
                height.round()
            ));
        } else {
            let below = resolved.order.iter().position(|&at| {
                rects[at].w < minimum_width - EDGE * extent
                    || rects[at].h < minimum_height - EDGE * extent
            });
            if let Some(place) = below {
                let rect = rects[resolved.order[place]];
                let needed = needed_plane(
                    &rects,
                    &resolved.shape.shares((1., 1.)),
                    (width, height),
                    (minimum_width, minimum_height),
                );
                plan.reason = Some(format!(
                    "card {} of the tree would be {} × {} points, below the minimum {} × {} points; the tree needs a plane of {} × {} points and the plane is {} × {} points",
                    place + 1,
                    rect.w.round(),
                    rect.h.round(),
                    minimum_width.round(),
                    minimum_height.round(),
                    needed.0,
                    needed.1,
                    width.round(),
                    height.round()
                ));
                plan.needed = Some(needed);
            }
            plan.rects = Some(rects);
        }
        if plan.reason.is_some() && proposing {
            plan.proposal = self.proposal(space, &resolved);
        }
        plan.resolved = Some(resolved);
        plan
    }

    /// proposal returns the nearest arrangement that can be built of the resolved tree: the most even grid of the same number of cards,
    /// each taking the entries of one card in reading order, or the most even grid of the largest number of cards that fits, whose
    /// last card takes the entries of the rest; null when no grid of one card fits.
    fn proposal(&self, space: &Space, resolved: &Resolved) -> Value {
        let entries = resolved_entries(resolved);
        // silent: a count that the space cannot hold evenly has no fitting rows.
        let fitting = |count: usize| most_even(space, count, true).ok().flatten();
        let total = entries.len();
        // The members of a group card are at least two cards, so a proposal of a group holds two cards or more.
        let floor = match &space.scope {
            Some(scope) if scope.owner.is_none() => 2,
            _ => 1,
        };
        let (count, rows) = match fitting(total) {
            Some(rows) => (total, rows),
            None => {
                let Some(rows) = fitting(floor) else {
                    return Value::Null;
                };
                // A grid of one card fewer in the same rows has cards at least as large, so the counts that fit end at one count.
                let (mut low, mut high, mut found) = (floor, total, rows);
                while high - low > 1 {
                    let middle = (low + high) / 2;
                    match fitting(middle) {
                        Some(rows) => {
                            low = middle;
                            found = rows;
                        }
                        None => high = middle,
                    }
                }
                (low, found)
            }
        };
        let mut groups: Vec<(Vec<Entry>, usize)> = entries.into_iter().take(count).collect();
        let rest: Vec<Entry> = resolved_entries(resolved)
            .into_iter()
            .skip(count)
            .flat_map(|(entries, _)| entries)
            .collect();
        if let Some(last) = groups.last_mut() {
            last.0.extend(rest);
        }
        let mut cards = groups.into_iter();
        let shape = grid_shape(&rows, || {
            // default: a group beyond the resolved entries holds no entries.
            let (entries, active) = cards.next().unwrap_or_default();
            Shape::Card {
                entries,
                active,
                weight: None,
            }
        });
        let plan = self.plan(space, shape, false, false);
        match plan.resolved {
            Some(resolved) => {
                json!({"tree": tree_value(&resolved), "cards": cards_value(space, &resolved, plan.rects.as_deref())})
            }
            None => Value::Null,
        }
    }

    /// apply builds the resolved tree in the shown space: it keeps the cards and the group cards that the tree keeps, moves the
    /// existing tabs into their cards, opens the new tabs, closes the tabs of `closed`, evens every cut, focuses the first content
    /// card in workbench order, and answers the tree, the cards, the kept and the closed tabs.
    fn apply(
        &mut self,
        space: &Space,
        resolved: Resolved,
        plane: Option<Bounds<Pixels>>,
        owner: Option<&str>,
    ) -> Result<Value, String> {
        let mut named = match space.layout.get("named") {
            // default: a layout that stores no tab counter has named no tab.
            None => 0,
            Some(named) => named
                .as_u64()
                .ok_or_else(|| format!("layout stores named {named}, which is not a count"))?,
        };
        let mut issued: Vec<String> = Vec::new();
        let mut tabs: Vec<Vec<Value>> = Vec::new();
        let held: Vec<(&str, &Value)> = space.tabs();
        let cards = resolved.shape.cards();
        for (at, (entries, _)) in cards.iter().enumerate() {
            let mut objects = Vec::new();
            for (place, entry) in entries.iter().enumerate() {
                match (&resolved.tabs[at][place], entry) {
                    (Some(id), _) => objects.push(
                        held.iter()
                            .find(|(_, tab)| tab["id"] == id.as_str())
                            .map(|(_, tab)| (*tab).clone())
                            .ok_or_else(|| format!("tab {id} is not a tab of the active space"))?,
                    ),
                    (None, Entry::New { plugin, params }) => {
                        let tab = loop {
                            let tab = self.issue_tab(
                                plugin,
                                Some(params).filter(|params| !params.is_null()),
                                named,
                            )?;
                            // default: the stored tab check does not require a text id, so a tab without one is keyed by the empty id.
                            let id = tab["id"].as_str().unwrap_or_default().to_string();
                            if !issued.contains(&id) {
                                issued.push(id);
                                break tab;
                            }
                        };
                        named += 1;
                        objects.push(tab);
                    }
                    (None, Entry::Tab(id)) => {
                        return Err(format!("tab {id} is not a tab of the active space"));
                    }
                }
            }
            tabs.push(objects);
        }
        let datas: Vec<Value> = cards
            .iter()
            .enumerate()
            .map(|(at, (_, active))| {
                let mut data = match &resolved.cards[at] {
                    Some(kept) => card_data_of(&space.tree, kept),
                    None => json!({}),
                };
                data["tabs"] = Value::from(tabs[at].clone());
                data["activeId"] = tabs[at][*active]["id"].clone();
                data
            })
            .collect();
        let built = build(
            space,
            &resolved.shape,
            &Ids::kept(&space.layout, &resolved),
            &datas,
            &resolved.names,
            true,
        )?;
        // The focus takes the first content card of the tree in workbench order.
        let focused = built
            .tree
            .cards()
            .into_iter()
            .find(|id| built.cards.contains(id));
        let layout = self.shown_layout_mut()?;
        let stored = built.tree.stored();
        for key in ["state", "leader", "lastCard"] {
            layout[key] = stored[key].clone();
        }
        layout["named"] = json!(named);
        layout["focusedId"] = json!(focused);
        // The group card of a request with owner records the calling tab as its owner
        // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
        if let (Some(owner), Some(group)) = (owner, built.groups.first())
            && let Some(Value::Object(data)) = box_data_mut(&mut layout["state"]["root"], group)
        {
            data.insert("owner".to_string(), json!(owner));
        }
        for tab in &resolved.closed {
            self.overlays_open.remove(tab);
            self.closed_tabs.insert(tab.clone());
        }
        // A request of one group card answers the group card that it built, a new group card by its new identifier.
        let group = space.scope.as_ref().map(|_| json!(built.groups.first()));
        let mut after = self.plan_space(plane, group.as_ref())?;
        // The answer reads the group card as it is now, owned when the apply recorded its owner
        // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
        if let Some(scope) = after.scope.as_mut()
            && let Some(group) = scope.group.clone()
        {
            scope.owner = self.group_owner(&group);
        }
        let tree = tree_value(&resolved_with(&resolved, &tabs));
        let shape = self.checked_shape(&after, &tree)?;
        let plan = self.plan(&after, shape, false, false);
        let applied = plan.resolved.ok_or("an applied tree resolves")?;
        let mut answer = json!({
            "tree": tree_value(&applied),
            "cards": cards_value(&after, &applied, plan.rects.as_deref()),
            "kept": resolved.kept,
            "closed": resolved.closed,
        });
        if let Some(group) = group {
            answer["group"] = group;
        }
        Ok(answer)
    }
}

impl Model {
    /// request_owner is the owner that a request with owner records for the group card of space, and no other tab than the owner of a
    /// group card that one already owns; None without owner ([owned groups](../../../docs/spec/groups.md#owned-groups)). owner true
    /// names the calling tab of caller, which must be a tab of the layout; a tab identifier names a tab of the layout for a caller that
    /// is a surface of the plugin of that tab, such as its service, or the tab itself. The refusals come before the plan, so a refused
    /// request changes nothing.
    fn request_owner(
        &self,
        params: &Value,
        space: &Space,
        caller: &Value,
    ) -> Result<Option<String>, String> {
        let Some(owner) = params.get("owner") else {
            return Ok(None);
        };
        let surface = caller["surface"]
            .as_str()
            .filter(|_| caller["kind"] == "surface");
        let named = match owner.as_str() {
            None => {
                let Some(surface) = surface.filter(|surface| space.every.contains_key(*surface))
                else {
                    // default: a caller without a kind is named by its surface or as core.
                    let name = surface.or(caller["kind"].as_str()).unwrap_or("core");
                    return Err(format!("owner needs a caller tab; {name} is not a tab"));
                };
                surface
            }
            Some(named) => {
                let Some(plugin) = space.every.get(named) else {
                    return Err(format!("owner {named} is not a tab"));
                };
                // A caller that is no surface, or a surface that the window does not hold, is no surface of the plugin of the tab.
                let Some(from) = surface.and_then(|surface| self.caller_plugin(surface)) else {
                    return Err(format!(
                        "owner {named} needs a caller surface of its plugin"
                    ));
                };
                if surface != Some(named) && from != *plugin {
                    return Err(format!(
                        "owner {named} is a tab of plugin {plugin}, not of the caller plugin {from}"
                    ));
                }
                named
            }
        };
        if let Some(group) = space
            .scope
            .as_ref()
            .and_then(|scope| scope.group.as_deref())
            && let Some(held) = self.group_owner(group).filter(|held| held != named)
        {
            return Err(format!("group {group} is owned by {held}"));
        }
        Ok(Some(named.to_string()))
    }

    /// caller_plugin returns the plugin of the surface of a caller: of a tab that a space of the window holds, of the open dialog, of a
    /// modal, of a tab overlay or of the service of a loaded plugin, None for a surface that the window does not hold
    /// ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)).
    fn caller_plugin(&self, surface: &str) -> Option<String> {
        if let Some(tab) = self
            .held_tabs()
            .into_iter()
            .find(|tab| tab["id"] == surface)
        {
            return tab["plugin"].as_str().map(str::to_string);
        }
        if let Some(dialog) = self
            .dialog
            .as_ref()
            .filter(|dialog| dialog.surface == surface)
        {
            return Some(dialog.plugin.clone());
        }
        if let Some(modal) = self.modals.iter().find(|modal| modal.tab == surface) {
            return Some(modal.plugin.clone());
        }
        if let Some((_, overlay)) = self.overlay_parts(surface) {
            return declared_overlay(self, overlay).map(|(plugin, _)| plugin.id.clone());
        }
        self.plugins
            .iter()
            .find(|plugin| {
                plugin.service.is_some() && service_id(&self.window, &plugin.id) == surface
            })
            .map(|plugin| plugin.id.clone())
    }

    /// group_owner returns the owner tab of the group card id of the shown space, as the data of its box records it, or None for a
    /// group of the person ([owned groups](../../../docs/spec/groups.md#owned-groups)).
    pub fn group_owner(&self, id: &str) -> Option<String> {
        let space = self.opened()?.active_space()?;
        box_data(&space["layout"]["state"]["root"], id)?["owner"]
            .as_str()
            .map(str::to_string)
    }

    /// release_groups releases each group of the shown space whose owner does not hold: its owner is no tab of a content card, or a
    /// tab whose plugin the window has not loaded. The box keeps its name and its leader and loses owner, tools, choices and choice
    /// ([owned groups](../../../docs/spec/groups.md#owned-groups)). The window runs it at its start, at each read of the workspace and
    /// before each write of the layout, so it follows each change of the layout and each read of a stored layout; a change of the loaded
    /// plugins reaches it through the new start of the workbench. It reports whether it released a group.
    pub fn release_groups(&mut self) -> bool {
        let Some(root) = self
            .opened()
            .and_then(|project| project.active_space())
            .map(|space| space["layout"]["state"]["root"].clone())
        else {
            return false;
        };
        let mut tabs = Vec::new();
        layout_tabs(&root, &mut tabs);
        let holds = |owner: &str| {
            tabs.iter().any(|(tab, plugin)| {
                tab == owner && self.plugins.iter().any(|loaded| &loaded.id == plugin)
            })
        };
        let mut gone = Vec::new();
        owned_boxes(&root, &mut gone);
        gone.retain(|(_, owner)| !holds(owner));
        if gone.is_empty() {
            return false;
        }
        let Ok(layout) = self.shown_layout_mut() else {
            return false;
        };
        for (group, _) in gone {
            if let Some(Value::Object(data)) = box_data_mut(&mut layout["state"]["root"], &group) {
                data.retain(|key, _| !OWNED_MEMBERS.contains(&key.as_str()));
            }
            // A released group of one member is no group of the person, so its member takes its place and its leader mark
            // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
            let root = layout["state"]["root"].take();
            let (root, member) = unwrap_single(root, &group);
            layout["state"]["root"] = root;
            if let Some(member) = member
                && !lead_moved(&mut layout["state"]["root"], &group, &member)
                && layout["leader"] == group.as_str()
            {
                layout["leader"] = json!(member);
            }
        }
        true
    }
}

/// owner_value refuses a member owner of a request other than true or a tab identifier, and owner without group
/// ([owned groups](../../../docs/spec/groups.md#owned-groups)).
fn owner_value(params: &Value) -> Result<(), String> {
    let named = |owner: &Value| owner.as_str().is_some_and(|tab| !tab.is_empty());
    match params.get("owner") {
        None => Ok(()),
        Some(owner) if *owner != Value::Bool(true) && !named(owner) => {
            Err("owner must be true or a tab identifier".to_string())
        }
        Some(_) if params.get("group").is_none() => Err("owner needs group".to_string()),
        Some(_) => Ok(()),
    }
}

/// box_data returns the data of the box id in the stored tree node, or None when the tree holds no such box.
pub(crate) fn box_data<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node["box"] == id {
        return node.get("data");
    }
    if let Some(inner) = node.get("inner") {
        return box_data(inner, id);
    }
    node["kids"]
        .as_array()?
        .iter()
        .find_map(|kid| box_data(&kid["node"], id))
}

/// box_data_mut returns the data of the box id in the stored tree node to change, or None when the tree holds no such box.
pub(crate) fn box_data_mut<'a>(node: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    if node["box"] == id {
        return node.get_mut("data");
    }
    if node.get("inner").is_some() {
        return box_data_mut(&mut node["inner"], id);
    }
    node.get_mut("kids")?
        .as_array_mut()?
        .iter_mut()
        .find_map(|kid| box_data_mut(&mut kid["node"], id))
}

/// layout_tabs adds to out the id and the plugin of each tab of each content card of the stored tree node.
fn layout_tabs(node: &Value, out: &mut Vec<(String, String)>) {
    if let Some(inner) = node.get("inner") {
        return layout_tabs(inner, out);
    }
    if let Some(kids) = node["kids"].as_array() {
        for kid in kids {
            layout_tabs(&kid["node"], out);
        }
        return;
    }
    if node["card"].as_str().is_some_and(is_place) {
        return;
    }
    for tab in node["data"]["tabs"].as_array().into_iter().flatten() {
        if let (Some(id), Some(plugin)) = (tab["id"].as_str(), tab["plugin"].as_str()) {
            out.push((id.to_string(), plugin.to_string()));
        }
    }
}

/// owned_boxes adds to out each box of the stored tree node whose data records an owner, with that owner.
fn owned_boxes(node: &Value, out: &mut Vec<(String, String)>) {
    if let Some(inner) = node.get("inner") {
        if let (Some(id), Some(owner)) = (node["box"].as_str(), node["data"]["owner"].as_str()) {
            out.push((id.to_string(), owner.to_string()));
        }
        return owned_boxes(inner, out);
    }
    for kid in node["kids"].as_array().into_iter().flatten() {
        owned_boxes(&kid["node"], out);
    }
}

/// Refusal is a refusal of a request of a plan: of the request itself, which fails the command, or of its tree, which is the reason
/// of a plan that is not feasible.
enum Refusal {
    Command(String),
    Plan(String),
}

/// request_shape reads the shape of a request of `core.layout.plan`: its tree, or the most even grid of count cards of plugin with
/// params.
fn request_shape(model: &Model, space: &Space, params: &Value) -> Result<Shape, Refusal> {
    let tree = params.get("tree");
    let counted = ["count", "plugin", "params"]
        .iter()
        .any(|key| params.get(*key).is_some());
    if params.get("group").is_some() && counted {
        return Err(Refusal::Command(
            "core.layout.plan takes group with tree, not count".to_string(),
        ));
    }
    match (tree, counted) {
        (Some(_), true) => {
            return Err(Refusal::Command(
                "core.layout.plan takes tree or count with plugin, not both".to_string(),
            ));
        }
        (Some(tree), false) => return model.checked_shape(space, tree).map_err(Refusal::Plan),
        (None, _) if params.get("count").is_none() || params.get("plugin").is_none() => {
            return Err(Refusal::Command(
                "core.layout.plan needs tree, or count with plugin".to_string(),
            ));
        }
        (None, _) => {}
    }
    let count = params["count"]
        .as_f64()
        .filter(|count| count.fract() == 0. && *count >= 1.)
        .ok_or_else(|| Refusal::Command("count must be a whole number of at least 1".to_string()))?
        as usize;
    let plugin = params["plugin"]
        .as_str()
        .ok_or_else(|| Refusal::Command("plugin must be a plugin id".to_string()))?;
    let entry =
        // default: an entry without params has the params null.
        json!({"plugin": plugin, "params": params.get("params").cloned().unwrap_or(Value::Null)});
    let card = || Shape::Card {
        entries: vec![Entry::New {
            plugin: plugin.to_string(),
            params: entry["params"].clone(),
        }],
        active: 0,
        weight: None,
    };
    if let Some(reason) = model.fullscreen_reason(space) {
        return Err(Refusal::Plan(reason));
    }
    let rows = match most_even(space, count, false) {
        // default: a count that no even rows hold takes one row.
        Ok(rows) => rows.unwrap_or_else(|| vec![count]),
        Err(reason) => return Err(Refusal::Plan(reason)),
    };
    let shape = grid_shape(&rows, card);
    // The entries of the grid are checked as the entries of a tree.
    let tree = tree_value(&Resolved {
        tabs: shape
            .cards()
            .iter()
            .map(|(entries, _)| vec![None; entries.len()])
            .collect(),
        cards: Vec::new(),
        groups: Vec::new(),
        names: Vec::new(),
        kept: Vec::new(),
        closed: Vec::new(),
        order: Vec::new(),
        shape,
    });
    model.checked_shape(space, &tree).map_err(Refusal::Plan)
}

/// Scored is a grid of rows with the mean absolute logarithm of the ratio of the width and the height of its cards.
type Scored = (f64, Vec<usize>);

/// most_even returns the rows of the most even grid of count cards on the plane of space: of the grids of r rows for r from 1 to
/// count, the grid whose every card has at least the minimum size and whose cards are nearest to a square, by the mean absolute
/// logarithm of the ratio of their width and height, and of two such grids the one of fewer rows; the search ends at the first grid
/// whose cards are lower than the minimum. Without a grid that fits it returns None with fitting, and otherwise the grid nearest to a
/// square of the grids that the search built.
fn most_even(space: &Space, count: usize, fitting: bool) -> Result<Option<Vec<usize>>, String> {
    let (minimum_width, minimum_height) = space.minimum();
    let extent = space.size().0.max(space.size().1);
    let (mut best_fit, mut best_any): (Option<Scored>, Option<Scored>) = (None, None);
    for r in 1..=count {
        let rows = even_rows(count, r);
        let shape = grid_shape(&rows, || Shape::Card {
            entries: Vec::new(),
            active: 0,
            weight: None,
        });
        let built = build(space, &shape, &Ids::fresh(&space.layout), &[], &[], false)?;
        let rects = built.rects();
        let square = rects
            .iter()
            .map(|rect| match rect.w > 0. && rect.h > 0. {
                true => (rect.w / rect.h).ln().abs(),
                false => f64::INFINITY,
            })
            .sum::<f64>()
            / rects.len() as f64;
        let fits = rects.iter().all(|rect| {
            rect.w >= minimum_width - EDGE * extent && rect.h >= minimum_height - EDGE * extent
        });
        if best_any.as_ref().is_none_or(|(best, _)| square < *best) {
            best_any = Some((square, rows.clone()));
        }
        if fits && best_fit.as_ref().is_none_or(|(best, _)| square < *best) {
            best_fit = Some((square, rows));
        }
        if rects
            .iter()
            .any(|rect| rect.h < minimum_height - EDGE * extent)
        {
            break;
        }
    }
    Ok(match (best_fit, fitting) {
        (Some((_, rows)), _) => Some(rows),
        (None, true) => None,
        (None, false) => best_any.map(|(_, rows)| rows),
    })
}

/// needed_plane returns the plane at which every card of rects, in the order of the tree, meets the minimum, rounded up to whole points:
/// a card of the share 1 / count of shares on an axis is drawn at (plane - corridors) / count, so for each card the plane less count
/// times what the card lacks, the largest over the cards. The need is rounded up after a rounding to a millionth, so a sum of equal
/// shares stays its whole number.
fn needed_plane(
    rects: &[Rect],
    shares: &[(f64, f64)],
    (width, height): (f64, f64),
    (minimum_width, minimum_height): (f64, f64),
) -> (f64, f64) {
    let mut needed = (f64::MIN, f64::MIN);
    for (rect, (across, down)) in rects.iter().zip(shares) {
        needed.0 = needed.0.max(width + across * (minimum_width - rect.w));
        needed.1 = needed.1.max(height + down * (minimum_height - rect.h));
    }
    let whole = |need: f64| ((need * 1e6).round() / 1e6).ceil();
    (whole(needed.0), whole(needed.1))
}

/// reading_order returns the indices of rects by the top and then the left edge, edges within a millionth of extent being one edge.
fn reading_order(rects: &[Rect], extent: f64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rects.len()).collect();
    let one = EDGE * extent;
    order.sort_by(|&a, &b| {
        let (ra, rb) = (rects[a], rects[b]);
        if (ra.y - rb.y).abs() > one {
            return ra.y.total_cmp(&rb.y);
        }
        if (ra.x - rb.x).abs() > one {
            return ra.x.total_cmp(&rb.x);
        }
        a.cmp(&b)
    });
    order
}

/// last_card returns the stored `lastCard` of a layout, 0 for a layout that the tree of its space refused, which reads none.
fn last_card(layout: &Value) -> u64 {
    // default: the tree of the space read the layout, whose lastCard is a count.
    layout["lastCard"].as_u64().unwrap_or_default()
}

/// resolve resolves the entries of shape against the plane of space in order, the reading order of its cards: an entry of a plugin
/// takes the first tab of the plane of the plugin with equal params that no entry names and no earlier entry takes, a card keeps the
/// card of the plane that holds its first existing tab, the first card without an existing tab keeps the first card of the plane that
/// no card keeps, the tabs of the plane that no entry names or takes close with close or stay at the end of the first card, and a
/// group keeps the group card of the plane that holds the card that its first card keeps.
fn resolve(space: &Space, mut shape: Shape, order: Vec<usize>, close: bool) -> Resolved {
    let cards = shape.cards();
    let named: HashSet<String> = cards
        .iter()
        .flat_map(|(entries, _)| entries.iter())
        .filter_map(|entry| match entry {
            Entry::Tab(id) => Some(id.clone()),
            Entry::New { .. } => None,
        })
        .collect();
    let plane = space.tabs();
    let mut taken: HashSet<String> = HashSet::new();
    let mut tabs: Vec<Vec<Option<String>>> = cards
        .iter()
        .map(|(entries, _)| vec![None; entries.len()])
        .collect();
    for &at in &order {
        for (place, entry) in cards[at].0.iter().enumerate() {
            tabs[at][place] = match entry {
                Entry::Tab(id) => Some(id.clone()),
                Entry::New { plugin, params } => plane
                    .iter()
                    .find(|(_, tab)| {
                        // default: the stored tab check does not require a text id, so a tab without one is keyed by the empty id.
                        let id = tab["id"].as_str().unwrap_or_default();
                        tab["plugin"] == plugin.as_str()
                            // default: a tab stored without params has the params null.
                            && same_json(tab.get("params").unwrap_or(&Value::Null), params)
                            && !named.contains(id)
                            && !taken.contains(id)
                    })
                    .and_then(|(_, tab)| tab["id"].as_str())
                    .map(|id| {
                        taken.insert(id.to_string());
                        id.to_string()
                    }),
            };
        }
    }
    let holder = |tab: &str| {
        plane
            .iter()
            .find(|(_, held)| held["id"] == tab)
            .map(|(card, _)| card.to_string())
    };
    let mut kept_cards: Vec<Option<String>> = vec![None; cards.len()];
    for &at in &order {
        let first = tabs[at].iter().flatten().next().and_then(|tab| holder(tab));
        if let Some(card) = first.filter(|card| !kept_cards.contains(&Some(card.clone()))) {
            kept_cards[at] = Some(card);
        }
    }
    if let Some(&at) = order
        .iter()
        .find(|&&at| tabs[at].iter().all(Option::is_none))
    {
        kept_cards[at] = space
            .cards
            .iter()
            .map(|(card, _)| card.clone())
            .find(|card| !kept_cards.contains(&Some(card.clone())));
    }
    let used: HashSet<&String> = tabs.iter().flatten().flatten().collect();
    let left: Vec<String> = plane
        .iter()
        .filter_map(|(_, tab)| tab["id"].as_str().map(str::to_string))
        .filter(|id| !used.contains(id))
        .collect();
    let (kept, closed) = match close {
        true => (Vec::new(), left),
        false => (left, Vec::new()),
    };
    if let Some(&first) = order.first() {
        let mut entries = shape.entries_mut();
        for id in &kept {
            entries[first].push(Entry::Tab(id.clone()));
            tabs[first].push(Some(id.clone()));
        }
    }
    let shape_groups = shape.groups();
    let rank = |card: usize| {
        order
            .iter()
            .position(|&at| at == card)
            // default: a card outside the order ranks after every card of it.
            .unwrap_or(usize::MAX)
    };
    let mut by_first: Vec<usize> = (0..shape_groups.len()).collect();
    by_first.sort_by_key(|&group| {
        let first = shape_groups[group]
            .0
            .iter()
            .map(|&card| rank(card))
            .min()
            // default: a group without cards ranks after every group.
            .unwrap_or(usize::MAX);
        (first, shape_groups[group].1)
    });
    let mut groups: Vec<Option<String>> = vec![None; shape_groups.len()];
    for &group in &by_first {
        let (members, depth) = &shape_groups[group];
        let Some(first) = members.iter().copied().min_by_key(|&card| rank(card)) else {
            continue;
        };
        let path = space.inside(
            kept_cards[first]
                .as_ref()
                .and_then(|card| space.tree.groups(card))
                // default: a card outside every group has no group.
                .unwrap_or_default(),
        );
        let candidate = path.get(*depth).or(path.last()).cloned();
        if let Some(candidate) =
            candidate.filter(|candidate| !groups.contains(&Some(candidate.clone())))
        {
            groups[group] = Some(candidate);
        }
    }
    // A kept group card keeps its name; a new group card takes its name, or the smallest Group `<n>` that no group of the space has,
    // numbered in reading order of its first card.
    let wanted = group_names(&shape);
    let mut names: Vec<String> = vec![String::new(); shape_groups.len()];
    let mut taken_names: Vec<String> = groups
        .iter()
        .flatten()
        .filter_map(|group| space.tree.name(group))
        .collect();
    for &group in &by_first {
        names[group] = match (&groups[group], &wanted[group]) {
            // default: a group without a name has the empty name.
            (Some(kept), _) => space.tree.name(kept).unwrap_or_default(),
            (None, Some(name)) => name.clone(),
            (None, None) => {
                let mut n = 1;
                while taken_names.contains(&format!("그룹 {n}")) {
                    n += 1;
                }
                format!("그룹 {n}")
            }
        };
        taken_names.push(names[group].clone());
    }
    Resolved {
        shape,
        tabs,
        cards: kept_cards,
        groups,
        names,
        kept,
        closed,
        order,
    }
}

/// group_names returns the name of each group of shape in the order of the tree, None for a group without a name.
fn group_names(shape: &Shape) -> Vec<Option<String>> {
    match shape {
        Shape::Split { children, .. } => children.iter().flat_map(group_names).collect(),
        Shape::Group { name, tree, .. } => std::iter::once(name.clone())
            .chain(group_names(tree))
            .collect(),
        Shape::Card { .. } => Vec::new(),
    }
}

/// resolved_entries returns the entries of each card of resolved in reading order with the index of its active entry, each existing
/// tab an entry {tab}.
fn resolved_entries(resolved: &Resolved) -> Vec<(Vec<Entry>, usize)> {
    let cards = resolved.shape.cards();
    resolved
        .order
        .iter()
        .map(|&at| {
            let entries = cards[at]
                .0
                .iter()
                .zip(&resolved.tabs[at])
                .map(|(entry, tab)| match tab {
                    Some(id) => Entry::Tab(id.clone()),
                    None => entry.clone(),
                })
                .collect();
            (entries, cards[at].1)
        })
        .collect()
}

/// resolved_with returns resolved whose new entries are the tabs that the apply opened for them.
fn resolved_with(resolved: &Resolved, tabs: &[Vec<Value>]) -> Resolved {
    Resolved {
        shape: resolved.shape.clone(),
        tabs: tabs
            .iter()
            .map(|objects| {
                objects
                    .iter()
                    .map(|tab| tab["id"].as_str().map(str::to_string))
                    .collect()
            })
            .collect(),
        cards: resolved.cards.clone(),
        groups: resolved.groups.clone(),
        names: resolved.names.clone(),
        kept: Vec::new(),
        closed: Vec::new(),
        order: resolved.order.clone(),
    }
}

/// tree_value returns the tree of resolved in the form of a request: an entry {tab} for each existing tab, an entry
/// {plugin, params} for each new tab, and each group with the name that the apply gives it.
fn tree_value(resolved: &Resolved) -> Value {
    fn visit(shape: &Shape, resolved: &Resolved, card: &mut usize, group: &mut usize) -> Value {
        match shape {
            Shape::Split {
                axis,
                children,
                weight,
            } => weighed(
                json!({
                    "direction": match axis { Axis::X => "row", Axis::Y => "column" },
                    "children": children.iter().map(|child| visit(child, resolved, card, group)).collect::<Vec<_>>(),
                }),
                *weight,
            ),
            Shape::Group { tree, weight, .. } => {
                // default: a group without a resolved name has the empty name.
                let name = resolved.names.get(*group).cloned().unwrap_or_default();
                *group += 1;
                weighed(
                    json!({"group": {"name": name}, "tree": visit(tree, resolved, card, group)}),
                    *weight,
                )
            }
            Shape::Card {
                entries,
                active,
                weight,
            } => {
                let tabs: Vec<Value> = entries
                    .iter()
                    .zip(&resolved.tabs[*card])
                    .map(|(entry, tab)| match (tab, entry) {
                        (Some(id), _) => json!({"tab": id}),
                        (None, Entry::New { plugin, params }) => {
                            json!({"plugin": plugin, "params": params})
                        }
                        (None, Entry::Tab(id)) => json!({"tab": id}),
                    })
                    .collect();
                *card += 1;
                weighed(json!({"tabs": tabs, "active": active}), *weight)
            }
        }
    }
    /// weighed returns node with the member weight when the request gave one.
    fn weighed(mut node: Value, weight: Option<f64>) -> Value {
        if let Some(weight) = weight {
            node["weight"] = json!(weight);
        }
        node
    }
    visit(&resolved.shape, resolved, &mut 0, &mut 0)
}

/// cards_value returns the cards of resolved in reading order, each `{card, frame, tabs, active, group}` with its frame in the window,
/// and none without rects.
fn cards_value(space: &Space, resolved: &Resolved, rects: Option<&[Rect]>) -> Value {
    let Some(rects) = rects else {
        return json!([]);
    };
    let cards = resolved.shape.cards();
    let groups = resolved.shape.groups();
    let plane = space.tabs();
    let cards: Vec<Value> = resolved
        .order
        .iter()
        .map(|&at| {
            let (entries, active) = &cards[at];
            let tabs: Vec<Value> = entries
                .iter()
                .zip(&resolved.tabs[at])
                .map(|(entry, tab)| match (tab, entry) {
                    (Some(id), _) => {
                        let held = plane.iter().find(|(_, held)| held["id"] == id.as_str()).map(|(_, held)| *held);
                        json!({
                            "tab": id,
                            "plugin": held.map_or(Value::Null, |held| held["plugin"].clone()),
                            // default: a tab without params has the params null.
                            "params": held.and_then(|held| held.get("params").cloned()).unwrap_or(Value::Null),
                        })
                    }
                    (None, Entry::New { plugin, params }) => json!({"tab": null, "plugin": plugin, "params": params}),
                    (None, Entry::Tab(id)) => json!({"tab": id, "plugin": null, "params": null}),
                })
                .collect();
            // The innermost group of the tree that holds the card names its group card; a card of the tree of a group card that no
            // group of that tree holds is a member of the group card of the request.
            let innermost = groups
                .iter()
                .enumerate()
                .filter(|(_, (members, _))| members.contains(&at))
                .max_by_key(|(_, (_, depth))| *depth);
            let group = match innermost {
                Some((group, _)) => resolved.groups[group].clone(),
                None => space.scope.as_ref().and_then(|scope| scope.group.clone()),
            };
            let rect = rects[at];
            json!({
                "card": resolved.cards[at],
                "frame": {"x": rect.x + space.origin.0, "y": rect.y + space.origin.1, "width": rect.w, "height": rect.h},
                "tabs": tabs,
                "active": active,
                "group": group,
            })
        })
        .collect();
    Value::from(cards)
}

/// plan_answer returns the answer of `core.layout.plan` for plan on space.
fn plan_answer(space: &Space, plan: &Plan) -> Value {
    let (width, height) = space.size();
    let (minimum_width, minimum_height) = space.minimum();
    let mut answer = json!({
        "feasible": plan.reason.is_none(),
        "tree": null,
        "cards": [],
        "plane": {"width": width, "height": height},
        "minimum": {"width": minimum_width, "height": minimum_height},
        "kept": [],
        "closed": [],
        "reason": plan.reason,
        "needed": plan.needed.map(|(width, height)| json!({"width": width, "height": height})),
        "proposal": plan.proposal,
    });
    if let Some(resolved) = &plan.resolved {
        answer["tree"] = tree_value(resolved);
        answer["cards"] = cards_value(space, resolved, plan.rects.as_deref());
        answer["kept"] = json!(resolved.kept);
        answer["closed"] = json!(resolved.closed);
    }
    // A plan of one group card names it, null for a new group card.
    if let Some(scope) = &space.scope {
        answer["group"] = json!(scope.group);
    }
    answer
}

/// refused_answer returns the answer of a plan whose tree the space refuses with reason.
fn refused_answer(space: &Space, reason: &str) -> Value {
    plan_answer(
        space,
        &Plan {
            resolved: None,
            rects: None,
            reason: Some(reason.to_string()),
            needed: None,
            proposal: Value::Null,
        },
    )
}

/// build builds shape on the plane of space: the content cards of the stored layout are replaced by the tree of shape, whose cards
/// and group cards take the ids of ids or new ids, the data datas and the names names, and every cut is evened. With a scope, only
/// the members of the group card of the scope change, built with the operations of the layout library ([build_scope]), and every
/// other node keeps its place and its share. judged is whether those operations judge the minimum size of a card: an apply builds
/// on the plane, and a plan measures on a copy without the minimum and judges the rectangles itself.
fn build(
    space: &Space,
    shape: &Shape,
    ids: &Ids,
    datas: &[Value],
    names: &[String],
    judged: bool,
) -> Result<Built, String> {
    let mut last = ids.last;
    let mut cards = Vec::new();
    let mut groups = Vec::new();
    let root = read_state(&space.layout["state"])?;
    let old = root.clone();
    let root = match &space.scope {
        None => {
            let content = node_of(shape, ids, datas, names, &mut last, &mut cards, &mut groups)?;
            canonical(replace_content(&root, &content)?)
        }
        Some(scope) => build_scope(
            space,
            scope,
            shape,
            ids,
            datas,
            names,
            judged,
            &mut last,
            &mut cards,
            &mut groups,
        )?,
    };
    let mut root = keep_owned(&old, &root);
    // The group card of a scope with an owner records it before the tree is read, so a group card of one card reads as owned; a new
    // group card is the first group that the build made.
    if let Some(Scope {
        group,
        owner: Some(owner),
        ..
    }) = &space.scope
        && let Some(group) = group.as_ref().or(groups.first())
    {
        root = with_owner(&root, group, owner);
    }
    let members = level_ids(&root);
    let stored_leader = space.layout["leader"]
        .as_str()
        .filter(|leader| members.iter().any(|member| member == leader));
    let first = cards.first().and_then(|first: &String| {
        members
            .iter()
            .find(|member| *member == first || node_holds(&root, member, first))
    });
    let leader = stored_leader
        .map(str::to_string)
        .or(first.cloned())
        .or_else(|| members.iter().find(|id| !is_place(id)).cloned());
    let mut layout = space.layout.clone();
    layout["state"] = json!({"root": root.to_json()});
    layout["leader"] = json!(leader);
    let highest = cards
        .iter()
        .chain(&groups)
        .filter_map(|id| card_number(id))
        .max()
        // default: a tree without numbered cards has numbered none.
        .unwrap_or_default();
    layout["lastCard"] = json!(last.max(highest).max(1));
    let mut tree = layout_tree(&layout, space.gap, space.plane)?;
    if space.scope.is_none() {
        tree.balance(false)?;
    }
    // Each split whose children have unequal weights gives them shares in the ratio of their weights; the shape of a scope is
    // built inside the group card of the scope, whose id comes first.
    let walked = match &space.scope {
        None => shape.clone(),
        Some(_) => Shape::Group {
            name: None,
            tree: Box::new(shape.clone()),
            weight: None,
        },
    };
    let mut weighings = Vec::new();
    weighed_splits(&walked, &cards, &groups, &mut (0, 0), &mut weighings);
    for weights in &weighings {
        tree.weigh(weights)?;
    }
    Ok(Built {
        tree,
        cards,
        groups,
    })
}

/// build_scope builds shape inside the group card of the scope of space with the operations of the layout library on a copy of the
/// grid of the plane ([a group of the plane](../../../docs/spec/cli.md#a-group-of-the-plane)), as the page workbench builds it, and
/// returns the root of the grid. The cards of shape take the ids of ids in the order of the shape, and a card without one a new id
/// after last, except that the first card of a plan keeps the first content card of the scope, which an apply keeps too; then the
/// groups of shape take theirs in the order of the tree, and then a new group card of the scope. A new group card is made first in
/// the place of its card, around that card alone for a tree of one card and else around it and another card of the tree; the group
/// cards inside the group card of the scope that no group of shape keeps are unwrapped; and the group card of the scope is built as
/// a kept group card ([LibraryBuild::realize_group]). A level that the card of the place led is led by the new group card
/// ([leader](../../../docs/spec/groups.md#leader)). cards and groups receive the ids of the cards and of the group cards of shape in
/// the order of the tree, the group card of the scope first.
#[allow(clippy::too_many_arguments)]
fn build_scope(
    space: &Space,
    scope: &Scope,
    shape: &Shape,
    ids: &Ids,
    datas: &[Value],
    names: &[String],
    judged: bool,
    last: &mut u64,
    cards: &mut Vec<String>,
    groups: &mut Vec<String>,
) -> Result<Node, String> {
    let issue = |last: &mut u64| {
        *last += 1;
        format!("card-{last}")
    };
    for at in 0..shape.cards().len() {
        let id = match ids.cards.get(at).cloned().flatten() {
            Some(id) => id,
            None => match space.cards.first() {
                Some((first, _)) if at == 0 && ids.cards.is_empty() => first.clone(),
                _ => issue(last),
            },
        };
        cards.push(id);
    }
    let mut inner = Vec::new();
    for at in 0..group_count(shape) {
        inner.push(match ids.groups.get(at).cloned().flatten() {
            Some(id) => id,
            None => issue(last),
        });
    }
    let made = match &scope.group {
        Some(group) => group.clone(),
        None => issue(last),
    };
    groups.push(made.clone());
    groups.extend(inner);
    let names: Vec<String> = std::iter::once(scope.name.clone())
        .chain(names.iter().cloned())
        .collect();
    let wrapped = Shape::Group {
        name: Some(scope.name.clone()),
        tree: Box::new(shape.clone()),
        weight: None,
    };
    let planned = planned_of(&wrapped, cards, groups, &names, &mut (0, 0));
    let mut grid = space.tree.grid().clone();
    if !judged {
        grid.set_min_width(0.)?;
        grid.set_min_height(0.)?;
    }
    let boxes = box_ids(&grid.to_node());
    let mut build = LibraryBuild {
        grid,
        kept: groups
            .iter()
            .filter(|id| boxes.contains(*id))
            .cloned()
            .collect(),
        planned: cards.iter().chain(groups.iter()).cloned().collect(),
        left: HashMap::new(),
        head: space.tree.head_step(),
    };
    let Planned::Group { tree, .. } = &planned else {
        return Err("the group card of a scope is a group".to_string());
    };
    if let Some(place) = &scope.place {
        let data = json!({"name": scope.name, "leader": place});
        match tree.as_ref() {
            // A new owned group card of one card is a box around the card of the place
            // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
            Planned::Card(_) => build.grid.wrap(place, &made, Some(data), build.head)?,
            Planned::Split { axis, .. } => {
                let other = cards
                    .iter()
                    .find(|id| *id != place)
                    .ok_or("a split holds at least two cards")?;
                let node = build.arriving(other);
                build
                    .grid
                    .group(place, side(*axis), &node, &made, Some(data), build.head)?;
            }
            Planned::Group { .. } => return Err("the tree of a group is no group".to_string()),
        }
        build.kept.insert(made.clone());
    }
    for held in build.within(&made) {
        if !build.kept.contains(&held) {
            build.grid.unwrap(&held)?;
        }
    }
    build.realize(&planned)?;
    if let Some(place) = &scope.place {
        for id in box_ids(&build.grid.to_node()) {
            let root = build.grid.to_node();
            let Some(Node::Box {
                data: Some(data), ..
            }) = box_in(&root, &id)
            else {
                continue;
            };
            if id != made && data["leader"] == place.as_str() {
                let mut data = data.clone();
                data["leader"] = json!(made);
                build.set_data(&id, data)?;
            }
        }
    }
    if !datas.is_empty() {
        for (id, data) in cards.iter().zip(datas) {
            build.set_data(id, data.clone())?;
        }
    }
    Ok(build.grid.to_node())
}

/// Planned is a node of a shape with the ids that a build gives it: a card, a split along its axis, or a group card with its name
/// and its tree.
enum Planned {
    Card(String),
    Split {
        axis: Axis,
        kids: Vec<Planned>,
    },
    Group {
        id: String,
        name: String,
        tree: Box<Planned>,
    },
}

/// planned_of returns the planned node of shape, whose cards take the ids of cards in the order of the tree and whose groups take the
/// ids of groups and the names of names in the order of the tree, where next counts the cards and the groups that came before.
fn planned_of(
    shape: &Shape,
    cards: &[String],
    groups: &[String],
    names: &[String],
    next: &mut (usize, usize),
) -> Planned {
    match shape {
        Shape::Card { .. } => {
            next.0 += 1;
            Planned::Card(cards[next.0 - 1].clone())
        }
        Shape::Split { axis, children, .. } => Planned::Split {
            axis: *axis,
            kids: children
                .iter()
                .map(|child| planned_of(child, cards, groups, names, next))
                .collect(),
        },
        Shape::Group { tree, .. } => {
            let at = next.1;
            next.1 += 1;
            let name = names
                .get(at)
                .cloned()
                .filter(|name| !name.is_empty())
                // default: a group without a name takes the UI word for group, since the stored form names every group card.
                .unwrap_or_else(|| "그룹".to_string());
            Planned::Group {
                id: groups[at].clone(),
                name,
                tree: Box::new(planned_of(tree, cards, groups, names, next)),
            }
        }
    }
}

/// group_count returns the number of the groups of shape.
fn group_count(shape: &Shape) -> usize {
    match shape {
        Shape::Card { .. } => 0,
        Shape::Split { children, .. } => children.iter().map(group_count).sum(),
        Shape::Group { tree, .. } => 1 + group_count(tree),
    }
}

/// box_ids returns the ids of the boxes of node in the order of the tree.
fn box_ids(node: &Node) -> Vec<String> {
    match node {
        Node::Card(_) => Vec::new(),
        Node::Box { id, inner, .. } => std::iter::once(id.clone()).chain(box_ids(inner)).collect(),
        Node::Cut { kids, .. } => kids.iter().flat_map(|(_, kid)| box_ids(kid)).collect(),
    }
}

/// side returns the side toward which a split along axis puts its children after the first.
fn side(axis: Axis) -> &'static str {
    match axis {
        Axis::X => "right",
        Axis::Y => "bottom",
    }
}

/// leader_of returns the member of the level that holds the top left of node: the group card of a group, else its first card.
fn leader_of(node: &Planned) -> String {
    match node {
        Planned::Card(id) | Planned::Group { id, .. } => id.clone(),
        Planned::Split { kids, .. } => leader_of(&kids[0]),
    }
}

/// LibraryBuild builds a planned tree on grid with the operations of the layout library, as buildTree of the page workbench does
/// (packages/workbench/layout-plan.js): kept holds the group cards that the tree keeps, planned the ids of the tree, left the nodes
/// that the build withdrew by their ids, and head the head of a new group card.
struct LibraryBuild {
    grid: Grid,
    kept: HashSet<String>,
    planned: HashSet<String>,
    left: HashMap<String, Node>,
    head: f64,
}

impl LibraryBuild {
    /// members returns the members of the level of the group card id.
    fn members(&self, id: &str) -> Vec<String> {
        let root = self.grid.to_node();
        match box_in(&root, id) {
            Some(Node::Box { inner, .. }) => level_ids(inner),
            _ => Vec::new(),
        }
    }

    /// within returns the group cards inside the group card id, at every depth.
    fn within(&self, id: &str) -> Vec<String> {
        let root = self.grid.to_node();
        match box_in(&root, id) {
            Some(Node::Box { inner, .. }) => box_ids(inner),
            _ => Vec::new(),
        }
    }

    /// arriving returns the node that the build withdrew as id, or a new card id when it withdrew none.
    fn arriving(&mut self, id: &str) -> Node {
        match self.left.remove(id) {
            Some(node) => node,
            None => Node::Card(Card {
                id: id.to_string(),
                data: None,
                fixed: false,
                width: None,
                height: None,
            }),
        }
    }

    fn set_data(&mut self, id: &str, data: Value) -> Result<(), String> {
        match self.grid.set_data(id, data) {
            true => Ok(()),
            false => Err(format!("card {id} is not a member of the layout")),
        }
    }

    /// unit_of returns the unit at the top left of node: a kept group card, or the card that a new group card starts with.
    fn unit_of(&self, node: &Planned) -> String {
        match node {
            Planned::Card(id) => id.clone(),
            Planned::Group { id, tree, .. } => match self.kept.contains(id) {
                true => id.clone(),
                false => self.unit_of(tree),
            },
            Planned::Split { kids, .. } => self.unit_of(&kids[0]),
        }
    }

    /// chain inserts the children of a split along axis from the index from on, each beside the unit of the child before it.
    fn chain(
        &mut self,
        axis: Axis,
        kids: &[Planned],
        from: usize,
        first: String,
    ) -> Result<(), String> {
        let mut target = first;
        for kid in &kids[from..] {
            let unit = self.unit_of(kid);
            let node = self.arriving(&unit);
            self.grid.insert(&[target], side(axis), &node)?;
            target = unit;
        }
        Ok(())
    }

    /// realize builds node, whose first unit is in place.
    fn realize(&mut self, node: &Planned) -> Result<(), String> {
        match node {
            Planned::Card(_) => Ok(()),
            Planned::Group { id, name, tree } => self.realize_group(id, name, tree),
            Planned::Split { axis, kids } => {
                let first = self.unit_of(&kids[0]);
                self.chain(*axis, kids, 1, first)?;
                kids.iter().try_for_each(|kid| self.realize(kid))
            }
        }
    }

    /// realize_group builds the group card id named name of tree. A kept group card keeps its box: its members are withdrawn but
    /// one, which takes the first unit of the tree, and an owned group card of one card holds that card alone
    /// ([owned groups](../../../docs/spec/groups.md#owned-groups)). A new group card is made around the first unit of its tree and the
    /// first unit of its second child.
    fn realize_group(&mut self, id: &str, name: &str, tree: &Planned) -> Result<(), String> {
        let data = json!({"name": name, "leader": leader_of(tree)});
        let unit = self.unit_of(tree);
        if self.kept.contains(id) {
            let members = self.members(id);
            let alone = match members.contains(&unit) {
                true => unit.clone(),
                // A unit that is not a member of the box takes the place of the first planned member, or of the first member when none is
                // planned.
                false => members
                    .iter()
                    .find(|member| self.planned.contains(*member))
                    .or(members.first())
                    .cloned()
                    .ok_or_else(|| format!("group {id} holds no card"))?,
            };
            for member in &members {
                if *member != alone {
                    let node = self.grid.withdraw(member)?;
                    self.left.insert(member.clone(), node);
                }
            }
            if unit != alone {
                let node = self.arriving(&unit);
                self.grid.insert(&[alone.clone()], "left", &node)?;
                let node = self.grid.withdraw(&alone)?;
                self.left.insert(alone, node);
            }
            self.set_data(id, data)?;
            if let Planned::Split { axis, kids } = tree {
                self.chain(*axis, kids, 1, unit)?;
            }
        } else {
            match tree {
                Planned::Split { axis, kids } => {
                    let second = self.unit_of(&kids[1]);
                    let node = self.arriving(&second);
                    self.grid
                        .group(&unit, side(*axis), &node, id, Some(data), self.head)?;
                    self.chain(*axis, kids, 2, second)?;
                }
                _ => self.grid.wrap(&unit, id, Some(data), self.head)?,
            }
        }
        match tree {
            Planned::Split { kids, .. } => kids.iter().try_for_each(|kid| self.realize(kid)),
            _ => Ok(()),
        }
    }
}

/// weighed_splits returns the member of the level of shape that holds its top left: the id of its group card for a group, else the
/// id of its first card, where cards and groups hold the ids of the cards and of the group cards of the shape in the order of the tree
/// and next counts the cards and the groups that came before. It adds to out the weights {member: weight} of each split of the shape
/// whose children have unequal weights, each child named by its member.
fn weighed_splits(
    shape: &Shape,
    cards: &[String],
    groups: &[String],
    next: &mut (usize, usize),
    out: &mut Vec<serde_json::Map<String, Value>>,
) -> String {
    match shape {
        Shape::Card { .. } => {
            next.0 += 1;
            cards[next.0 - 1].clone()
        }
        Shape::Group { tree, .. } => {
            next.1 += 1;
            let id = groups[next.1 - 1].clone();
            weighed_splits(tree, cards, groups, next, out);
            id
        }
        Shape::Split { children, .. } => {
            let members: Vec<String> = children
                .iter()
                .map(|child| weighed_splits(child, cards, groups, next, out))
                .collect();
            let first = children[0].weight();
            if children.iter().any(|child| child.weight() != first) {
                out.push(
                    members
                        .iter()
                        .zip(children)
                        .map(|(member, child)| (member.clone(), json!(child.weight())))
                        .collect(),
                );
            }
            members[0].clone()
        }
    }
}

/// node_holds returns whether the box member of root holds the card id.
fn node_holds(root: &Node, member: &str, id: &str) -> bool {
    fn find<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
        match node {
            Node::Box { id: own, inner, .. } => {
                if own == id {
                    Some(node)
                } else {
                    find(inner, id)
                }
            }
            Node::Cut { kids, .. } => kids.iter().find_map(|(_, kid)| find(kid, id)),
            Node::Card(_) => None,
        }
    }
    find(root, member).is_some_and(|node| node.cards().iter().any(|card| card.id == id))
}

/// node_of returns the node of shape: a card takes the id that ids keeps for it or a new id and its data, a group a box of its tree
/// with its name and the first of its members as its leader, and a split a cut of equal shares.
fn node_of(
    shape: &Shape,
    ids: &Ids,
    datas: &[Value],
    names: &[String],
    last: &mut u64,
    cards: &mut Vec<String>,
    groups: &mut Vec<String>,
) -> Result<Node, String> {
    match shape {
        Shape::Card { .. } => {
            let at = cards.len();
            let id = match ids.cards.get(at).cloned().flatten() {
                Some(id) => id,
                None => {
                    *last += 1;
                    format!("card-{last}")
                }
            };
            cards.push(id.clone());
            Ok(Node::Card(Card {
                id,
                data: datas.get(at).cloned(),
                fixed: false,
                width: None,
                height: None,
            }))
        }
        Shape::Split { axis, children, .. } => {
            let share = 1.0 / children.len() as f64;
            let kids = children
                .iter()
                .map(|child| {
                    node_of(child, ids, datas, names, last, cards, groups).map(|node| (share, node))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Node::Cut { axis: *axis, kids })
        }
        Shape::Group { tree, .. } => {
            let at = groups.len();
            let id = match ids.groups.get(at).cloned().flatten() {
                Some(id) => id,
                None => {
                    *last += 1;
                    format!("card-{last}")
                }
            };
            groups.push(id.clone());
            let inner = node_of(tree, ids, datas, names, last, cards, groups)?;
            // default: a level without cards has the empty leader.
            let leader = level_ids(&inner).into_iter().next().unwrap_or_default();
            // A group of a plan without a name takes a placeholder, since the stored form names every group card.
            let name = names
                .get(at)
                .cloned()
                .filter(|name| !name.is_empty())
                // default: a group without a name takes the UI word for group.
                .unwrap_or_else(|| "그룹".to_string());
            Ok(Node::Box {
                id,
                data: Some(json!({"name": name, "leader": leader})),
                inner: Box::new(inner),
            })
        }
    }
}

/// unwrap_single returns node with the box group replaced by its inner node when that node is no cut, the one member of the box, and
/// the identifier of that member; node unchanged and None otherwise.
fn unwrap_single(mut node: Value, group: &str) -> (Value, Option<String>) {
    if node["box"] == group {
        if node["inner"].get("cut").is_some() {
            return (node, None);
        }
        let inner = node["inner"].take();
        // default: an inner node is a card or a box, and each names itself.
        let member = inner["card"]
            .as_str()
            .or(inner["box"].as_str())
            .map(str::to_string);
        return (inner, member);
    }
    if node.get("inner").is_some() {
        let (inner, member) = unwrap_single(node["inner"].take(), group);
        node["inner"] = inner;
        return (node, member);
    }
    let mut found = None;
    // A card has no kids, and node["kids"] would write the member kids null into it.
    if let Some(kids) = node.get_mut("kids").and_then(Value::as_array_mut) {
        for kid in kids {
            let (child, member) = unwrap_single(kid["node"].take(), group);
            kid["node"] = child;
            found = found.or(member);
        }
    }
    (node, found)
}

/// lead_moved gives the leader mark of the box group to member in the box whose data names group as its leader, and reports whether
/// such a box was found.
fn lead_moved(node: &mut Value, group: &str, member: &str) -> bool {
    if node.get("box").is_some() {
        if node["data"]["leader"] == group {
            node["data"]["leader"] = json!(member);
            return true;
        }
        return lead_moved(&mut node["inner"], group, member);
    }
    // A card has no kids, and node["kids"] would write the member kids null into it.
    node.get_mut("kids")
        .and_then(Value::as_array_mut)
        .is_some_and(|kids| {
            kids.iter_mut()
                .any(|kid| lead_moved(&mut kid["node"], group, member))
        })
}

/// with_owner returns root with owner recorded in the data of the box group.
fn with_owner(root: &Node, group: &str, owner: &str) -> Node {
    match root {
        Node::Box { id, data, inner } => {
            let mut data = data.clone();
            if id == group
                && let Some(Value::Object(fields)) = data.as_mut()
            {
                fields.insert("owner".to_string(), json!(owner));
            }
            Node::Box {
                id: id.clone(),
                data,
                inner: Box::new(with_owner(inner, group, owner)),
            }
        }
        Node::Cut { axis, kids } => Node::Cut {
            axis: *axis,
            kids: kids
                .iter()
                .map(|(share, kid)| (*share, with_owner(kid, group, owner)))
                .collect(),
        },
        Node::Card(card) => Node::Card(card.clone()),
    }
}

/// The members of the data of a group box that its owner holds (docs/spec/groups.md#storage).
const OWNED_MEMBERS: [&str; 4] = ["owner", "tools", "choices", "choice"];

/// keep_owned returns root with the members of the owner of each kept group card copied from the box of the same id in old, so a
/// kept group card keeps its owner, tools and choices (docs/spec/groups.md#storage).
fn keep_owned(old: &Node, root: &Node) -> Node {
    fn owned_of(node: &Node, target: &str) -> Option<Map<String, Value>> {
        match node {
            Node::Box { id, data, .. } if id == target => Some(
                data.as_ref()
                    .and_then(Value::as_object)
                    .map(|data| {
                        data.iter()
                            .filter(|(key, _)| OWNED_MEMBERS.contains(&key.as_str()))
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect()
                    })
                    // default: a box without data holds no member of an owner.
                    .unwrap_or_default(),
            ),
            Node::Box { inner, .. } => owned_of(inner, target),
            Node::Cut { kids, .. } => kids.iter().find_map(|(_, kid)| owned_of(kid, target)),
            Node::Card(_) => None,
        }
    }
    match root {
        Node::Box { id, data, inner } => {
            let mut data = data.clone();
            if let (Some(Value::Object(fields)), Some(owned)) = (data.as_mut(), owned_of(old, id)) {
                fields.extend(owned);
            }
            Node::Box {
                id: id.clone(),
                data,
                inner: Box::new(keep_owned(old, inner)),
            }
        }
        Node::Cut { axis, kids } => Node::Cut {
            axis: *axis,
            kids: kids
                .iter()
                .map(|(share, kid)| (*share, keep_owned(old, kid)))
                .collect(),
        },
        Node::Card(_) => root.clone(),
    }
}

/// has_place returns whether node holds a window sidebar.
fn has_place(node: &Node) -> bool {
    node.cards().iter().any(|card| is_place(&card.id))
}

/// replace_content returns root with its content cards replaced by content: the content of a cut beside window sidebars takes the
/// place and the shares of the kids that hold no window sidebar, so every window sidebar keeps its span.
fn replace_content(root: &Node, content: &Node) -> Result<Node, String> {
    if !has_place(root) {
        return Ok(content.clone());
    }
    let Node::Cut { axis, kids } = root else {
        return Ok(root.clone());
    };
    let pure: Vec<usize> = (0..kids.len())
        .filter(|&at| !has_place(&kids[at].1))
        .collect();
    if pure.is_empty() {
        let mut placed = false;
        let mut out = Vec::new();
        for (share, kid) in kids {
            let holds = kid.cards().iter().any(|card| !is_place(&card.id));
            match holds && !placed {
                true => {
                    placed = true;
                    out.push((*share, replace_content(kid, content)?));
                }
                false if holds => {
                    return Err(
                        "the layout holds content cards on two sides of a window sidebar"
                            .to_string(),
                    );
                }
                false => out.push((*share, kid.clone())),
            }
        }
        return Ok(Node::Cut {
            axis: *axis,
            kids: out,
        });
    }
    if pure.windows(2).any(|pair| pair[1] != pair[0] + 1) {
        return Err("the layout holds content cards on two sides of a window sidebar".to_string());
    }
    let share: f64 = pure.iter().map(|&at| kids[at].0).sum();
    let mut out = Vec::new();
    for (at, (kid_share, kid)) in kids.iter().enumerate() {
        if at == pure[0] {
            out.push((share, content.clone()));
        } else if !pure.contains(&at) {
            out.push((*kid_share, kid.clone()));
        }
    }
    Ok(Node::Cut {
        axis: *axis,
        kids: out,
    })
}

/// canonical returns node in the canonical form of the layout library: a cut of one kid is that kid, and a kid that is a cut of the
/// axis of its cut gives its kids to that cut with their shares of its share.
fn canonical(node: Node) -> Node {
    match node {
        Node::Cut { axis, kids } => {
            let mut out: Vec<(f64, Node)> = Vec::new();
            for (share, kid) in kids {
                match canonical(kid) {
                    Node::Cut {
                        axis: inner,
                        kids: inside,
                    } if inner == axis => {
                        out.extend(inside.into_iter().map(|(part, kid)| (share * part, kid)));
                    }
                    kid => out.push((share, kid)),
                }
            }
            match out.len() {
                1 => out.remove(0).1,
                _ => Node::Cut { axis, kids: out },
            }
        }
        Node::Box { id, data, inner } => Node::Box {
            id,
            data,
            inner: Box::new(canonical(*inner)),
        },
        card => card,
    }
}

impl Model {
    /// issue_tab returns a new tab of plugin with params whose title counts named tabs before it, with the origin without a
    /// directory, since a tab of a layout that the window applies has no source tab
    /// ([tab origin](../../../docs/spec/projects.md#tab-origin)).
    fn issue_tab(&self, plugin: &str, params: Option<&Value>, named: u64) -> Result<Value, String> {
        let mut tab = self.new_tab(plugin, params, json!({"directory": null}))?;
        tab["title"] = json!(format!("탭 {}", named + 1));
        Ok(tab)
    }
}
