//! The group cards of a space ([group cards](../../../../docs/spec/groups.md)). A space has one grid of the layout
//! library, and a group card is a box of its tree whose data is `{name, leader}`: the tree is the one source of the
//! groups, so the members, the level and the path of a card are read from the tree at each query. The tree keeps the
//! leader of the root level and the largest issued card number beside the grid, gives the grid the head of every group
//! card, and runs the group commands as operations of the library, which refuses a result that draws a changed node
//! below its minimum.

use serde_json::{Map, Value, json};
use soksak_sok::json_write::Finite;

use super::cuts::{Side, unknown_side};
use super::grid::Grid;
use super::outline::Rect;
use super::state::{Axis, Card, Node};
use super::tree::is_place;

/// The refusal of a stored layout that holds `groups`, the group list of the earlier form
/// ([storage](../../../../docs/spec/groups.md#storage)).
pub(super) const EARLIER_GROUP_LIST: &str =
    "layout stores groups, the group list of the earlier form; the group cards are boxes of state";

/// The sizes that the tree draws with: the head height of a group card, and whether the cards share one line at the
/// seam, where a frame and a header take no gap ([drawn rectangles](../../../../docs/spec/groups.md#drawn-rectangles)).
#[derive(Clone, Copy, Debug)]
pub struct GroupOptions {
    pub head: f64,
    pub seam: bool,
}

/// The grid of one space with its group cards.
#[derive(Clone)]
pub struct GroupTree {
    grid: Grid,
    head: f64,
    seam: bool,
    /// The head step of every group card, `head_step` read once where the sizes enter: the head, and the gap where cards do
    /// not share a seam. The grid takes it as JSON, so it holds a number JSON can carry.
    step: Finite,
    /// The leader of the root level, or `None` while the root level holds only window sidebars.
    leader: Option<String>,
    /// The largest card number that the space issued (`lastCard`).
    last: u64,
}

/// The line spans of a card or of the cards inside a group card: first and last column, first and last row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub c0: usize,
    pub c1: usize,
    pub r0: usize,
    pub r1: usize,
}

/// A drawn stretch of a divider of the grid ([drawing](../../../../docs/spec/groups.md#drawing)): its key, the axis
/// and the line of its boundary, its grab area in plane points, and whether it draws its grip.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnDivider {
    pub key: String,
    pub axis: Axis,
    pub line: usize,
    pub rect: Rect,
    pub grip: bool,
}

impl DrawnDivider {
    /// The divider in the form of the shared cases: `{key, axis, line, x, y, w, h, grip}`, or the refusal of a rectangle JSON
    /// cannot carry with its path.
    pub fn to_json(&self) -> Result<Value, String> {
        let [x, y, w, h] = self.rect.finite(&format!("dividers.{}", self.key))?;
        Ok(json!({
            "key": self.key, "axis": self.axis.name(), "line": self.line,
            "x": x, "y": y, "w": w, "h": h, "grip": self.grip,
        }))
    }
}

/// GROUP_NAME_LIMIT is the most characters of the name of a group card
/// ([commands](../../../../docs/spec/groups.md#commands)).
pub const GROUP_NAME_LIMIT: usize = 40;

/// fits_group_name returns whether text has 1 to [GROUP_NAME_LIMIT] characters, Unicode scalar values.
fn fits_group_name(text: &str) -> bool {
    (1..=GROUP_NAME_LIMIT).contains(&text.chars().count())
}

/// group_name returns the name of a group card that `name` gives: `name` with the white space at both ends removed, which
/// holds 1 to [GROUP_NAME_LIMIT] characters; another name is refused with `group name must be 1 to 40 characters: <name>`.
pub fn group_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if !fits_group_name(trimmed) {
        return Err(format!(
            "group name must be 1 to {GROUP_NAME_LIMIT} characters: {trimmed}"
        ));
    }
    Ok(trimmed.to_string())
}

/// How far in points a line may extend into a header across the line without crossing it: a line beside a header
/// that extends into its end by 1 point or less does not cross it ([drawing](../../../../docs/spec/groups.md#drawing)).
pub const HEAD_TOLERANCE: f64 = 1.;

/// The parts along the line of `axis` of `rect`, a stretch of a rule or the grab area of a divider, that cross no
/// header of `heads`: a header that the stretch extends into by more than [HEAD_TOLERANCE] across the line takes its
/// own stretch out of it ([drawing](../../../../docs/spec/groups.md#drawing)). A line of the axis `x` runs along y.
pub fn clear_of_heads(axis: Axis, rect: Rect, heads: &[Rect]) -> Vec<(f64, f64)> {
    // The span of a rectangle across the line and along it.
    let spans = |r: &Rect| match axis {
        Axis::X => ((r.x, r.x + r.w), (r.y, r.y + r.h)),
        Axis::Y => ((r.y, r.y + r.h), (r.x, r.x + r.w)),
    };
    let ((a0, a1), (from, to)) = spans(&rect);
    let mut parts = vec![(from, to)];
    for head in heads {
        let ((h0, h1), (s0, s1)) = spans(head);
        if a1.min(h1) - a0.max(h0) <= HEAD_TOLERANCE {
            continue;
        }
        parts = parts
            .into_iter()
            .flat_map(|(start, end)| {
                if end <= s0 || start >= s1 {
                    return vec![(start, end)];
                }
                [(start, s0), (s1, end)]
                    .into_iter()
                    .filter(|(start, end)| end > start)
                    .collect()
            })
            .collect();
    }
    parts
}

/// The id of a card or a box node, and "" for a cut.
fn node_id(node: &Node) -> &str {
    match node {
        Node::Card(card) => &card.id,
        Node::Box { id, .. } => id,
        Node::Cut { .. } => "",
    }
}

/// The members of a level whose node is `node`: the cards and the boxes of the node that no box inside it holds.
fn level_nodes(node: &Node) -> Vec<&Node> {
    match node {
        Node::Cut { kids, .. } => kids.iter().flat_map(|(_, kid)| level_nodes(kid)).collect(),
        other => vec![other],
    }
}

/// The ids of the members of the level whose node is `node`.
pub fn level_ids(node: &Node) -> Vec<String> {
    level_nodes(node)
        .into_iter()
        .map(|member| node_id(member).to_string())
        .collect()
}

/// The box `id` inside `node`, or `None`.
pub fn box_in<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
    match node {
        Node::Box { id: own, inner, .. } => {
            if own == id {
                Some(node)
            } else {
                box_in(inner, id)
            }
        }
        Node::Cut { kids, .. } => kids.iter().find_map(|(_, kid)| box_in(kid, id)),
        Node::Card(_) => None,
    }
}

/// The ids of the boxes of `node` that hold the card or the box `id`, outermost first, and its node; `None` when the
/// tree holds no node `id`.
fn walk<'a>(node: &'a Node, id: &str, path: &mut Vec<&'a Node>) -> Option<&'a Node> {
    if node_id(node) == id {
        return Some(node);
    }
    match node {
        Node::Box { inner, .. } => {
            path.push(node);
            let found = walk(inner, id, path);
            if found.is_none() {
                path.pop();
            }
            found
        }
        Node::Cut { kids, .. } => kids.iter().find_map(|(_, kid)| walk(kid, id, path)),
        Node::Card(_) => None,
    }
}

/// A new content card without data.
fn fresh(id: &str) -> Node {
    Node::Card(Card {
        id: id.to_string(),
        data: None,
        fixed: false,
        width: None,
        height: None,
    })
}

/// The data `{name, leader}` of the box of a group card.
fn box_data(name: &str, leader: &str) -> Value {
    json!({"name": name, "leader": leader})
}

/// The optional members of the data of a group box, which a group that a plugin owns holds (docs/spec/groups.md#storage).
const OWNED_MEMBERS: [&str; 4] = ["owner", "tools", "choices", "choice"];

/// The card tools that the owner of a group may show, the actions of the tool row (docs/spec/groups.md#storage).
const CARD_TOOLS: [&str; 8] = ["add", "x", "y", "gx", "gy", "leader", "fullscreen", "close"];

/// Whether `name` is a group name as stored: 1 to [GROUP_NAME_LIMIT] characters without white space at either end.
fn stored_group_name(name: &str) -> bool {
    fits_group_name(name) && name.trim() == name
}

/// The texts of `value` when it is a list of different texts of which each passes `holds`.
fn different_texts(value: &Value, holds: impl Fn(&str) -> bool) -> Option<Vec<&str>> {
    let texts = value
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<Vec<&str>>>()?;
    let distinct = texts
        .iter()
        .enumerate()
        .all(|(i, text)| holds(text) && !texts[..i].contains(text));
    distinct.then_some(texts)
}

/// Checks the members of a group that a plugin owns with the refusals of [storage](../../../../docs/spec/groups.md#storage):
/// `tools`, `choices` and `choice` are held only with `owner`, and `choice` only as one of `choices`.
fn check_owned(id: &str, fields: &serde_json::Map<String, Value>) -> Result<(), String> {
    match fields.get("owner") {
        Some(owner) if !owner.as_str().is_some_and(|owner| !owner.is_empty()) => {
            return Err(format!(
                "group {id} stores the owner {owner}, which is not a tab identifier"
            ));
        }
        Some(_) => {}
        None => {
            if let Some(member) = OWNED_MEMBERS[1..]
                .iter()
                .find(|key| fields.contains_key(**key))
            {
                return Err(format!("group {id} stores {member} without an owner"));
            }
        }
    }
    if let Some(tools) = fields.get("tools")
        && different_texts(tools, |tool| CARD_TOOLS.contains(&tool)).is_none()
    {
        return Err(format!(
            "group {id} stores the tools {tools}, which is not a list of different card tools"
        ));
    }
    let choices = match fields.get("choices") {
        None => Vec::new(),
        Some(choices) => match different_texts(choices, stored_group_name) {
            Some(list) if list.len() >= 2 => list,
            _ => {
                return Err(format!(
                    "group {id} stores the choices {choices}, which is not a list of two or more different names of 1 to {GROUP_NAME_LIMIT} characters"
                ));
            }
        },
    };
    if let Some(choice) = fields.get("choice")
        && !choice
            .as_str()
            .is_some_and(|choice| choices.contains(&choice))
    {
        return Err(format!(
            "group {id} stores the choice {choice}, which is not one of its choices"
        ));
    }
    Ok(())
}

/// A member of the data of a box as a string.
fn data_text<'a>(node: &'a Node, member: &str) -> &'a str {
    match node {
        Node::Box {
            data: Some(data), ..
        // default: a box without the member stores no name or leader, which the empty text means.
        } => data.get(member).and_then(Value::as_str).unwrap_or(""),
        _ => "",
    }
}

/// The text of a JSON value in a refusal, without white space, and `undefined` for an absent value.
fn compact(value: Option<&Value>) -> String {
    value.map_or_else(|| "undefined".into(), Value::to_string)
}

/// `n` of a card id `card-<n>`.
pub fn card_number(id: &str) -> Option<u64> {
    let text = id.strip_prefix("card-")?;
    // silent: a suffix that is no u64 makes the id no numbered card id.
    let n: u64 = text.parse().ok()?;
    (n > 0 && n.to_string() == text).then_some(n)
}

/// The leader of the level `label` read from its stored value among `members`.
fn read_leader(
    label: &str,
    raw: Option<&Value>,
    members: &[String],
) -> Result<Option<String>, String> {
    let lead = members.iter().any(|id| !is_place(id));
    match raw {
        None => return Err(format!("level {label} has no leader")),
        Some(Value::Null) if lead => return Err(format!("level {label} has no leader")),
        Some(Value::Null) => return Ok(None),
        Some(_) => {}
    }
    let leader = raw
        .and_then(Value::as_str)
        .filter(|id| members.iter().any(|member| member == id));
    let Some(leader) = leader else {
        return Err(format!(
            "level {label} names the leader {}, which is not a member of that level",
            compact(raw).trim_matches('"')
        ));
    };
    if is_place(leader) {
        return Err(format!(
            "level {label} names the window sidebar {leader} as its leader"
        ));
    }
    Ok(Some(leader.to_string()))
}

/// Reads the group cards of the node of a level: each box, its data, its name, its members and its leader. Every id
/// goes into `seen`.
fn read_level(node: &Node, seen: &mut Vec<String>) -> Result<(), String> {
    match node {
        Node::Cut { kids, .. } => kids.iter().try_for_each(|(_, kid)| read_level(kid, seen)),
        Node::Card(card) => {
            seen.push(card.id.clone());
            Ok(())
        }
        Node::Box { id, data, inner } => {
            seen.push(id.clone());
            let fields = data.as_ref().and_then(Value::as_object);
            let Some(fields) = fields.filter(|fields| {
                fields.contains_key("name")
                    && fields.contains_key("leader")
                    && fields.keys().all(|key| {
                        key == "name" || key == "leader" || OWNED_MEMBERS.contains(&key.as_str())
                    })
            }) else {
                return Err(format!(
                    "layout stores the group {id} with the data {}, which is not {{name, leader, owner?, tools?, choices?, choice?}}",
                    compact(data.as_ref())
                ));
            };
            if !fields["name"].as_str().is_some_and(stored_group_name) {
                return Err(format!(
                    "group {id} stores the name {}, which is not 1 to {GROUP_NAME_LIMIT} characters",
                    compact(fields.get("name"))
                ));
            }
            check_owned(id, fields)?;
            read_level(inner, seen)?;
            let members = level_ids(inner);
            if let Some(side) = members.iter().find(|member| is_place(member)) {
                return Err(format!("group {id} holds the window sidebar {side}"));
            }
            // An owned group may hold one member ([owned groups](../../../../docs/spec/groups.md#owned-groups)).
            if !matches!(**inner, Node::Cut { .. }) && !fields.contains_key("owner") {
                return Err(format!("group {id} holds fewer than two cards"));
            }
            read_leader(&format!("group {id}"), fields.get("leader"), &members)?;
            Ok(())
        }
    }
}

impl GroupTree {
    /// Reads the stored layout of a space, `{state, leader, lastCard}`, into a grid with `options`, and refuses a
    /// layout of another form with the text of [storage](../../../../docs/spec/groups.md#storage).
    pub fn read(layout: &Value, options: &Value, sizes: GroupOptions) -> Result<GroupTree, String> {
        // default: a layout without state reads as the state null, which the state reader refuses.
        let grid = Grid::new(Some(layout.get("state").unwrap_or(&Value::Null)), options)?;
        if layout.get("groups").is_some() {
            return Err(EARLIER_GROUP_LIST.into());
        }
        let root = grid.to_node();
        let mut seen = Vec::new();
        read_level(&root, &mut seen)?;
        let leader = read_leader("root", layout.get("leader"), &level_ids(&root))?;
        let raw = layout.get("lastCard");
        let refused = || {
            format!(
                "layout stores lastCard {}, which is not the largest issued card number",
                compact(raw)
            )
        };
        let last = raw
            .and_then(Value::as_f64)
            .filter(|last| *last >= 1.0 && last.fract() == 0.0 && *last <= f64::from(i32::MAX))
            .ok_or_else(refused)? as u64;
        if seen
            .iter()
            .filter_map(|id| card_number(id))
            .any(|n| n > last)
        {
            return Err(refused());
        }
        let step = Finite::at(
            "head",
            if sizes.seam {
                sizes.head
            } else {
                sizes.head + grid.gap()
            },
        )?;
        let mut tree = GroupTree {
            grid,
            head: sizes.head,
            seam: sizes.seam,
            step,
            leader,
            last,
        };
        tree.reframe();
        Ok(tree)
    }

    /// The grid of the space.
    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// The largest card number that the space issued.
    pub fn last_card(&self) -> u64 {
        self.last
    }

    /// The stored form of the layout: the tree of the grid with the group cards as boxes, the leader of the root
    /// level, or null, and `lastCard`.
    pub fn stored(&self) -> Value {
        json!({"state": self.grid.to_json(), "leader": self.leader, "lastCard": self.last})
    }

    // ---- the tree ---------------------------------------------------------------------------------------------

    /// The tree of the grid.
    pub(crate) fn root(&self) -> Node {
        self.grid.to_node()
    }

    /// The group cards that hold the card or the box `id`, outermost first, or `None` when `id` is no card or box of
    /// the tree.
    pub fn groups(&self, id: &str) -> Option<Vec<String>> {
        let root = self.root();
        let mut path = Vec::new();
        walk(&root, id, &mut path)?;
        Some(path.iter().map(|node| node_id(node).to_string()).collect())
    }

    /// The owned members that the cards of the nearest group of the card `id` that a plugin owns read: `Some(tools)`, the tools that
    /// its owner shows or `None` when it stores none, or `None` for a card of the person
    /// ([card tools](../../../../docs/spec/example-model.md#card-tools)).
    pub fn owned_tools(&self, id: &str) -> Option<Option<Vec<String>>> {
        let root = self.root();
        self.groups(id)?.iter().rev().find_map(|group| {
            let Some(Node::Box {
                data: Some(Value::Object(data)),
                ..
            }) = box_in(&root, group)
            else {
                return None;
            };
            data.contains_key("owner").then(|| {
                data.get("tools").and_then(Value::as_array).map(|tools| {
                    tools
                        .iter()
                        .filter_map(|tool| tool.as_str().map(str::to_string))
                        .collect()
                })
            })
        })
    }

    /// The group card that holds the card `id`, or `None` for a member of the root level or an id that is no card.
    pub fn parent(&self, id: &str) -> Option<String> {
        self.groups(id).and_then(|mut path| path.pop())
    }

    /// The level of the card `id`: 0 for a member of the root level.
    pub fn level(&self, id: &str) -> Option<usize> {
        self.groups(id).map(|path| path.len())
    }

    /// The group path of the card `id` as `core.card.get` reports it: `{card, name}` from the outermost group card.
    pub fn path(&self, id: &str) -> Option<Value> {
        let root = self.root();
        let mut path = Vec::new();
        walk(&root, id, &mut path)?;
        Some(Value::Array(
            path.iter()
                .map(|node| json!({"card": node_id(node), "name": data_text(node, "name")}))
                .collect(),
        ))
    }

    /// Whether `id` is a group card.
    pub fn is_group(&self, id: &str) -> bool {
        self.grid.is_box(id)
    }

    /// Whether `id` is a card or a group card of the space.
    pub fn holds(&self, id: &str) -> bool {
        self.grid.taken(id)
    }

    /// The name of the group card `id`.
    pub fn name(&self, id: &str) -> Option<String> {
        let root = self.root();
        box_in(&root, id).map(|node| data_text(node, "name").to_string())
    }

    /// The members of the level `key`: the root level for `None`, or the group card that `key` names.
    pub fn members(&self, key: Option<&str>) -> Vec<String> {
        let root = self.root();
        match key {
            None => level_ids(&root),
            Some(key) => match box_in(&root, key) {
                Some(Node::Box { inner, .. }) => level_ids(inner),
                _ => Vec::new(),
            },
        }
    }

    /// The leader of the level `key`, or `None` for a level without a leader.
    pub fn leader(&self, key: Option<&str>) -> Option<String> {
        match key {
            None => self.leader.clone(),
            Some(key) => {
                let root = self.root();
                box_in(&root, key)
                    .map(|node| data_text(node, "leader").to_string())
                    .filter(|leader| !leader.is_empty())
            }
        }
    }

    /// The data of the box `key` with `name` and `leader`, which keeps the members of its owner (docs/spec/groups.md#storage).
    fn kept_data(&self, key: &str, name: &str, leader: &str) -> Value {
        let mut data = box_data(name, leader);
        let root = self.root();
        if let (
            Some(Node::Box {
                data: Some(Value::Object(held)),
                ..
            }),
            Value::Object(fields),
        ) = (box_in(&root, key), &mut data)
        {
            for (member, value) in held {
                if OWNED_MEMBERS.contains(&member.as_str()) {
                    fields.insert(member.clone(), value.clone());
                }
            }
        }
        data
    }

    /// Sets the leader of the level `key`.
    fn set_leader(&mut self, key: Option<&str>, id: Option<&str>) {
        match key {
            None => self.leader = id.map(str::to_string),
            Some(key) => {
                if let Some(name) = self.name(key) {
                    // default: a level without a leader stores the empty leader.
                    let data = self.kept_data(key, &name, id.unwrap_or_default());
                    self.grid.set_data(key, data);
                }
            }
        }
    }

    /// The line spans of the card or the group card `id`: of a group card the smallest first and the largest last
    /// lines of the cards inside it.
    pub fn span(&self, id: &str) -> Option<Span> {
        if let Some(card) = self.grid.card(id) {
            return Some(Span {
                c0: card.c0,
                c1: card.c1,
                r0: card.r0,
                r1: card.r1,
            });
        }
        let root = self.root();
        let node = box_in(&root, id)?;
        node.cards()
            .iter()
            .filter_map(|card| self.grid.card(&card.id))
            .fold(None, |span: Option<Span>, card| {
                Some(match span {
                    None => Span {
                        c0: card.c0,
                        c1: card.c1,
                        r0: card.r0,
                        r1: card.r1,
                    },
                    Some(span) => Span {
                        c0: span.c0.min(card.c0),
                        c1: span.c1.max(card.c1),
                        r0: span.r0.min(card.r0),
                        r1: span.r1.max(card.r1),
                    },
                })
            })
    }

    /// The ids in reading order: by the first row line, then by the first column line.
    pub fn ordered(&self, mut ids: Vec<String>) -> Vec<String> {
        let key = |id: &String| {
            self.span(id)
                .map_or((usize::MAX, usize::MAX), |span| (span.r0, span.c0))
        };
        ids.sort_by_key(key);
        ids
    }

    /// Every card and group card of the space in workbench order: the members of the root level in reading order,
    /// each group card followed by its members in reading order.
    pub fn cards(&self) -> Vec<String> {
        fn visit(tree: &GroupTree, ids: Vec<String>, out: &mut Vec<String>) {
            for id in tree.ordered(ids) {
                out.push(id.clone());
                if tree.is_group(&id) {
                    visit(tree, tree.members(Some(&id)), out);
                }
            }
        }
        let mut out = Vec::new();
        visit(self, self.members(None), &mut out);
        out
    }

    /// The content cards that the card `id` is or holds, in workbench order.
    pub fn content_inside(&self, id: &str) -> Vec<String> {
        let root = self.root();
        let Some(node) = box_in(&root, id) else {
            return if self.grid.card(id).is_some() {
                vec![id.to_string()]
            } else {
                Vec::new()
            };
        };
        let inside: Vec<String> = node.cards().iter().map(|card| card.id.clone()).collect();
        self.cards()
            .into_iter()
            .filter(|card| inside.contains(card))
            .collect()
    }

    // ---- drawing ----------------------------------------------------------------------------------------------

    /// How far one header moves the boxes below it down: the header and the corridor below it, and the header alone
    /// at the seam, where its bottom line is the line between them.
    pub(crate) fn head_step(&self) -> f64 {
        if self.seam {
            self.head
        } else {
            self.head + self.grid.gap()
        }
    }

    /// The head height of a group card.
    pub fn head(&self) -> f64 {
        self.head
    }

    /// The drawn rectangle of the card or the group card `id`
    /// ([drawn rectangles](../../../../docs/spec/groups.md#drawn-rectangles)): the rectangle of the library moved
    /// down and made shorter by the headers of the group cards that hold it and start on its first row line.
    pub fn rect(&self, id: &str) -> Option<Rect> {
        let mut rect = self.grid.rect(id)?;
        // silent: the grid records the heads of each card and box that it draws, so a card with a rectangle has heads.
        let heads = self.grid.heads_above(id).ok()?;
        rect.y += heads;
        rect.h -= heads;
        Some(rect)
    }

    /// The header of the group card `id`: a row of the head height at the top of its drawn rectangle.
    pub fn head_rect(&self, id: &str) -> Option<Rect> {
        if !self.is_group(id) {
            return None;
        }
        let rect = self.rect(id)?;
        Some(Rect {
            h: self.head,
            ..rect
        })
    }

    /// The headers of the group cards of the space in workbench order.
    pub fn head_rects(&self) -> Vec<Rect> {
        self.cards()
            .iter()
            .filter_map(|id| self.head_rect(id))
            .collect()
    }

    /// The dividers of the grid as drawn with the grip length `grip`
    /// ([drawing](../../../../docs/spec/groups.md#drawing)): each cut where it would cross a group header, so a divider
    /// of a line inside a group starts below the stacked headers. A divider cut in parts keeps its key on the first
    /// part, and each next part adds its index after a colon. Each part draws its grip at its center while it is at
    /// least `grip` long, so no grip reaches into a header.
    pub fn drawn_dividers(&self, grip: f64) -> Result<Vec<DrawnDivider>, String> {
        let heads = self.head_rects();
        let mut out = Vec::new();
        for divider in self.grid.dividers()? {
            let number = |name: &str| {
                divider[name]
                    .as_f64()
                    .ok_or_else(|| format!("the divider {divider} has no number {name}"))
            };
            let key = divider["key"]
                .as_str()
                .ok_or_else(|| format!("the divider {divider} has no key"))?;
            let axis = divider["axis"]
                .as_str()
                .and_then(Axis::parse)
                .ok_or_else(|| format!("the divider {divider} has no axis"))?;
            let line = divider["line"]
                .as_u64()
                .ok_or_else(|| format!("the divider {divider} has no line"))?;
            let whole = Rect {
                x: number("x")?,
                y: number("y")?,
                w: number("w")?,
                h: number("h")?,
            };
            for (k, (from, to)) in clear_of_heads(axis, whole, &heads).into_iter().enumerate() {
                let rect = match axis {
                    Axis::X => Rect {
                        y: from,
                        h: to - from,
                        ..whole
                    },
                    Axis::Y => Rect {
                        x: from,
                        w: to - from,
                        ..whole
                    },
                };
                out.push(DrawnDivider {
                    key: match k {
                        0 => key.to_string(),
                        k => format!("{key}:{k}"),
                    },
                    axis,
                    line: line as usize,
                    rect,
                    grip: to - from >= grip,
                });
            }
        }
        Ok(out)
    }

    /// The rectangle of the group card `id` and of each card and group card inside it, in workbench order, while the
    /// group card is shown across `area`, laid out as if it were the whole space
    /// ([card commands on a group card](../../../../docs/spec/groups.md#card-commands-on-a-group-card)): its box is
    /// the root of a plane of the size of `area` with the gap, the minimum, the frames and the heads of the grid, so
    /// each kid takes its fraction of the extent less the fixed costs, and each card inside it stands below the
    /// headers that the plane draws inside its top. `None` for an id that is no group card, and the refusal of an area JSON
    /// cannot carry with its path.
    pub fn fullscreen(&self, id: &str, area: Rect) -> Result<Option<Vec<(String, Rect)>>, String> {
        let root = self.root();
        let Some(whole) = box_in(&root, id) else {
            return Ok(None);
        };
        let options = json!({
            "gap": Finite::at("fullscreen.gap", self.grid.gap())?,
            "minWidth": Finite::at("fullscreen.minWidth", self.grid.min_width())?,
            "minHeight": Finite::at("fullscreen.minHeight", self.grid.min_height())?,
            "frames": self.grid.frames(),
            "width": Finite::at("fullscreen.width", area.w)?,
            "height": Finite::at("fullscreen.height", area.h)?,
        });
        let mut plane = match Grid::new(Some(&json!({"root": whole.to_json()})), &options) {
            Ok(plane) => plane,
            Err(error) => unreachable!("the box of the group card {id}: {error}"),
        };
        let inside: Vec<String> = self
            .cards()
            .into_iter()
            .filter(|card| {
                card != id && (box_in(whole, card).is_some() || plane.card(card).is_some())
            })
            .collect();
        let step = self.step;
        let heads: Map<String, Value> = inside
            .iter()
            .filter(|card| self.is_group(card))
            .map(|card| (card.clone(), json!(step)))
            .chain([(id.to_string(), json!(step))])
            .collect();
        if let Err(error) = plane.set_heads(&heads) {
            unreachable!("the heads of the group card {id}: {error}");
        }
        let mut out = vec![(id.to_string(), area)];
        for card in inside {
            let (Some(rect), Ok(heads)) = (plane.rect(&card), plane.heads_above(&card)) else {
                unreachable!("the plane of the group card {id} holds {card}");
            };
            out.push((
                card,
                Rect {
                    x: area.x + rect.x,
                    y: area.y + rect.y + heads,
                    w: rect.w,
                    h: (rect.h - heads).max(0.0),
                },
            ));
        }
        Ok(Some(out))
    }

    /// Gives the grid the frames of the drawing and the head of every group card: the header and the corridor below
    /// it, which the library lays inside the top of its box.
    fn reframe(&mut self) {
        let mut heads = Map::new();
        fn visit(node: &Node, step: Finite, heads: &mut Map<String, Value>) {
            match node {
                Node::Box { id, inner, .. } => {
                    heads.insert(id.clone(), json!(step));
                    visit(inner, step, heads);
                }
                Node::Cut { kids, .. } => kids.iter().for_each(|(_, kid)| visit(kid, step, heads)),
                Node::Card(_) => {}
            }
        }
        visit(&self.root(), self.step, &mut heads);
        let mode = if self.seam { "none" } else { "corridor" };
        if let Err(error) = self.grid.set_frames(&json!(mode)) {
            unreachable!("the frames {mode} of the grid: {error}");
        }
        if let Err(error) = self.grid.set_heads(&heads) {
            unreachable!("the heads of the boxes of the grid: {error}");
        }
    }

    // ---- operations -------------------------------------------------------------------------------------------

    /// Runs `change` and keeps its result; a refusal puts the tree back and returns the refusal.
    fn attempt<T>(
        &mut self,
        change: impl FnOnce(&mut GroupTree) -> Result<T, String>,
    ) -> Result<T, String> {
        let kept = self.clone();
        match change(self) {
            Ok(value) => {
                self.reframe();
                Ok(value)
            }
            Err(error) => {
                *self = kept;
                Err(error)
            }
        }
    }

    /// The next card id of the space.
    fn issue(&mut self) -> String {
        self.last += 1;
        format!("card-{}", self.last)
    }

    /// Refuses an id that is no card or group card of the space.
    fn require_card(&self, id: &str) -> Result<(), String> {
        if self.holds(id) {
            Ok(())
        } else {
            Err(format!("card {id} is not a member of the layout"))
        }
    }

    /// Refuses an id that is no group card.
    fn require_group(&self, id: &str) -> Result<(), String> {
        if self.is_group(id) {
            Ok(())
        } else {
            Err(format!("card {id} is not a group"))
        }
    }

    /// The default name of a new group card: the UI word for group, a space and the smallest positive `n` that no group card has.
    fn group_name(&self) -> String {
        let taken: Vec<String> = self.cards().iter().filter_map(|id| self.name(id)).collect();
        let mut n = 1;
        loop {
            let name = format!("그룹 {n}");
            if !taken.contains(&name) {
                return name;
            }
            n += 1;
        }
    }

    /// Keeps the leader rule of the level `key` that the card `id` left: when it led the level, the first remaining
    /// member in reading order that is no window sidebar leads it.
    fn detach(&mut self, key: Option<&str>, id: &str) {
        if self.leader(key).as_deref() != Some(id) {
            return;
        }
        let next = self
            .ordered(self.members(key))
            .into_iter()
            .find(|member| member != id && !is_place(member));
        self.set_leader(key, next.as_deref());
    }

    /// Replaces the group card `key`, when it holds one member, with that member, which takes its place and its leader
    /// mark ([closing](../../../../docs/spec/groups.md#closing)). An owned group keeps its one member
    /// ([owned groups](../../../../docs/spec/groups.md#owned-groups)).
    fn collapse(&mut self, key: Option<&str>) -> Result<(), String> {
        let Some(key) = key else { return Ok(()) };
        let members = self.members(Some(key));
        // The group card key is owned when its own data records an owner; owned_tools reads the group cards around key, not key.
        let root = self.root();
        let owned = matches!(
            box_in(&root, key),
            Some(Node::Box {
                data: Some(Value::Object(data)),
                ..
            }) if data.contains_key("owner")
        );
        if !self.is_group(key) || members.len() != 1 || owned {
            return Ok(());
        }
        let outer = self.parent(key);
        if self.leader(outer.as_deref()).as_deref() == Some(key) {
            self.set_leader(outer.as_deref(), Some(&members[0]));
        }
        self.grid.unwrap(key)
    }

    /// `core.group.create`: groups the card `id` with a new content card toward `side`, and returns the group card
    /// and the new card.
    pub fn create(&mut self, id: &str, side: &str) -> Result<(String, String), String> {
        if is_place(id) {
            return Err(format!(
                "card {id} is a window sidebar; a group holds content cards and group cards"
            ));
        }
        Side::parse(side).ok_or_else(|| unknown_side(side))?;
        self.require_card(id)?;
        self.attempt(|tree| {
            let name = tree.group_name();
            let key = tree.parent(id);
            let (group, born) = (tree.issue(), tree.issue());
            let step = tree.head_step();
            tree.grid
                .group(
                    id,
                    side,
                    &fresh(&born),
                    &group,
                    Some(box_data(&name, id)),
                    step,
                )
                .map_err(|error| format!("card {id} cannot hold a group toward {side}: {error}"))?;
            if tree.leader(key.as_deref()).as_deref() == Some(id) {
                tree.set_leader(key.as_deref(), Some(&group));
            }
            Ok((group, born))
        })
    }

    /// `core.card.split`: puts a new content card beside the card `id` toward `side` and returns its id. The new card of
    /// a content card joins the group that holds the card, and the new card of a group card joins the level that holds
    /// the group card ([splitting](../../../../docs/spec/groups.md#splitting)).
    pub fn split(&mut self, id: &str, side: &str) -> Result<String, String> {
        let toward = Side::parse(side).ok_or_else(|| unknown_side(side))?;
        self.require_card(id)?;
        self.attempt(|tree| {
            let born = tree.issue();
            let made = if tree.is_group(id) {
                tree.grid
                    .insert(&[id.to_string()], side, &fresh(&born))
                    .map(|_| ())
            } else {
                // A split toward top or bottom of a card drawn below headers cuts at a new line, so the two drawn
                // halves under the headers take one height.
                let below = toward.axis() == Axis::Y && tree.grid.heads_above(id)? > 0.0;
                tree.grid
                    .split_toward(id, side, &json!({"id": born, "newLine": below}))
                    .map(|_| ())
            };
            made.map_err(|error| format!("card {id} cannot split toward {side}: {error}"))?;
            Ok(born)
        })
    }

    /// The add of a card to a group card: puts a new content card into the group card `id` at the right edge of its
    /// rectangle, beside its members, and returns its id.
    pub fn add(&mut self, id: &str) -> Result<String, String> {
        self.require_group(id)?;
        self.attempt(|tree| {
            let born = tree.issue();
            let members = tree.members(Some(id));
            tree.grid
                .insert(&members, "right", &fresh(&born))
                .map_err(|error| format!("card {id} cannot split toward right: {error}"))?;
            Ok(born)
        })
    }

    /// The new card of a tab drop on a node: puts a new content card beside `target` toward `side` into the level of
    /// `target`, or with `centre` into the group card `target` at the right edge of its rectangle, as the ADD of a drop
    /// puts the card of a tab, and returns its id ([moving and dropping](../../../../docs/spec/groups.md#moving-and-dropping)).
    pub fn insert(&mut self, target: &[String], side: &str) -> Result<String, String> {
        let op = format!("move to {side} of {}", target.join(", "));
        self.attempt(|tree| {
            let born = tree.issue();
            let (at, toward) = match side {
                "centre" => (tree.members(Some(&target[0])), "right"),
                _ => (target.to_vec(), side),
            };
            tree.grid
                .insert(&at, toward, &fresh(&born))
                .map_err(|error| format!("card {born} cannot {op}: {error}"))?;
            Ok(born)
        })
    }

    /// `core.card.close`: closes the card `id` with every card inside it and returns the content cards that it closed.
    /// A group card left with one member is replaced by that member
    /// ([closing](../../../../docs/spec/groups.md#closing)).
    pub fn close(&mut self, id: &str) -> Result<Vec<String>, String> {
        self.require_card(id)?;
        let closed = self.content_inside(id);
        self.attempt(|tree| {
            let key = tree.parent(id);
            if tree.is_group(id) {
                if !tree.grid.close(id) {
                    return Err(format!(
                        "card {id} cannot close: no kid of its cut can grow"
                    ));
                }
            } else {
                let free = tree.grid.cards().iter().filter(|card| !card.fixed).count();
                if tree.grid.card(id).is_some_and(|card| card.fixed) || free <= 1 {
                    return Err(format!(
                        "card {id} cannot close: it is the last card of the layout"
                    ));
                }
                if !tree.grid.close(id) {
                    return Err(format!(
                        "card {id} cannot close: no kid of its cut can grow"
                    ));
                }
            }
            tree.detach(key.as_deref(), id);
            tree.collapse(key.as_deref())
        })?;
        Ok(closed)
    }

    /// `core.group.dissolve`: replaces the group card `id` with its members in the level that holds it.
    pub fn dissolve(&mut self, id: &str) -> Result<(), String> {
        self.require_group(id)?;
        self.attempt(|tree| {
            let key = tree.parent(id);
            if tree.leader(key.as_deref()).as_deref() == Some(id) {
                let inner = tree.leader(Some(id));
                tree.set_leader(key.as_deref(), inner.as_deref());
            }
            tree.grid.unwrap(id)
        })
    }

    /// `core.grid.size`: sets the size in points of the card `id` on `axis`, or removes it with `None`, as [Grid::set_size] does,
    /// and returns false for a card that the grid does not hold, no axis and a size that is no finite number from zero.
    pub fn set_size(&mut self, id: &str, axis: Option<Axis>, px: Option<f64>) -> bool {
        self.grid.set_size(id, axis, px)
    }

    /// `core.group.rename`: sets the name of the group card `id` to `name` with the white space at both ends removed,
    /// and returns the name.
    pub fn rename(&mut self, id: &str, name: &str) -> Result<String, String> {
        self.require_group(id)?;
        let trimmed = group_name(name)?;
        // default: a group without a leader stores the empty leader.
        let leader = self.leader(Some(id)).unwrap_or_default();
        let data = self.kept_data(id, &trimmed, &leader);
        self.grid.set_data(id, data);
        Ok(trimmed)
    }

    /// `core.group.leader`: makes the card `id` the leader of its level and returns the group card that holds it, or
    /// `None` for the root level.
    pub fn lead(&mut self, id: &str) -> Result<Option<String>, String> {
        if is_place(id) {
            return Err(format!(
                "card {id} is a window sidebar and cannot lead a level"
            ));
        }
        self.require_card(id)?;
        let key = self.parent(id);
        self.set_leader(key.as_deref(), Some(id));
        Ok(key)
    }

    /// The refusal of a move of the card `id` to `side` of `target` before the layout is asked, in the order of the
    /// refusals of [commands](../../../../docs/spec/groups.md#commands).
    pub fn check_move(&self, id: &str, target: &[String], side: &str) -> Result<(), String> {
        if is_place(id) {
            return Err(format!("card {id} is a window sidebar and does not move"));
        }
        self.require_card(id)?;
        if target.is_empty() {
            return Err(format!("card {id} cannot move beside no card"));
        }
        for card in target {
            if is_place(card) {
                return Err(format!(
                    "card {card} is a window sidebar; a card does not move beside it"
                ));
            }
            self.require_card(card)?;
        }
        // The card itself names its vacated slot, which is no change; a target inside it is refused.
        let itself = target.len() == 1 && target[0] == id && side != "strip";
        let outside = target.iter().any(|card| {
            card != id
                && !self
                    .groups(card)
                    .is_some_and(|groups| groups.iter().any(|group| group == id))
        });
        if !itself && !outside {
            return Err(format!("card {id} cannot move into itself"));
        }
        if side == "strip" && self.is_group(id) {
            return Err(format!("card {id} is a group and holds no tabs"));
        }
        if side == "strip" && self.is_group(&target[0]) {
            return Err(format!(
                "card {} is a group and has no tab strip",
                target[0]
            ));
        }
        if (side == "centre" || side == "strip") && target.len() > 1 {
            return Err(format!(
                "card {id} moves to the {side} of one card, not of {}",
                target.join(", ")
            ));
        }
        if side != "centre" && side != "strip" && Side::parse(side).is_none() {
            return Err(format!(
                "unknown side {side}; use left, right, top, bottom, centre or strip"
            ));
        }
        Ok(())
    }

    /// The member of the level of `card` whose edge lies on the line of the edge of `card` toward `side` and which
    /// spans the same two lines across that side, or `None`.
    pub fn neighbour(&self, card: &str, side: &str) -> Option<String> {
        let from = self.span(card)?;
        self.ordered(self.members(self.parent(card).as_deref()))
            .into_iter()
            .filter(|id| id != card && !is_place(id))
            .find(|id| {
                let Some(other) = self.span(id) else {
                    return false;
                };
                let rows = other.r0 == from.r0 && other.r1 == from.r1;
                let columns = other.c0 == from.c0 && other.c1 == from.c1;
                match side {
                    "right" => rows && other.c0 == from.c1,
                    "left" => rows && other.c1 == from.c0,
                    "bottom" => columns && other.r0 == from.r1,
                    "top" => columns && other.r1 == from.r0,
                    _ => false,
                }
            })
    }

    /// Whether the card `id` already stands where a move to `side` of `target` puts it: the target names its vacated
    /// slot, or the card is the neighbour of the target toward side in its level, or with `centre` a member of the
    /// group card target at the right edge of its rectangle from its top to its bottom.
    fn placed(&self, id: &str, target: &[String], side: &str) -> bool {
        if self.grid.vacates(id, target, side) {
            return true;
        }
        let [target] = target else { return false };
        if side == "centre" {
            if self.parent(id).as_deref() != Some(target.as_str()) {
                return false;
            }
            let (Some(card), Some(group)) = (self.span(id), self.span(target)) else {
                return false;
            };
            return card.c1 == group.c1 && card.r0 == group.r0 && card.r1 == group.r1;
        }
        self.parent(id) == self.parent(target)
            && self.neighbour(target, side).as_deref() == Some(id)
    }

    /// The exchange of the card `id` with the content card `other`: each place keeps the size it is drawn at and the
    /// leader mark of its level.
    fn exchange(&mut self, id: &str, other: &str) -> Result<(), String> {
        self.attempt(|tree| {
            let (ka, kb) = (tree.parent(id), tree.parent(other));
            let (la, lb) = (tree.leader(ka.as_deref()), tree.leader(kb.as_deref()));
            tree.grid
                .exchange(id, other)
                .map_err(|error| format!("card {id} cannot move to centre of {other}: {error}"))?;
            if ka == kb {
                if la.as_deref() == Some(id) {
                    tree.set_leader(ka.as_deref(), Some(other));
                } else if la.as_deref() == Some(other) {
                    tree.set_leader(ka.as_deref(), Some(id));
                }
            } else {
                if la.as_deref() == Some(id) {
                    tree.set_leader(ka.as_deref(), Some(other));
                }
                if lb.as_deref() == Some(other) {
                    tree.set_leader(kb.as_deref(), Some(id));
                }
            }
            Ok(())
        })
    }

    /// `core.card.move` without tabs: moves the card `id` beside `target` on `side` into the level of `target`, or with
    /// `centre` into the group card `target` at the right edge of its rectangle, or exchanges it with the content card
    /// `target` ([commands](../../../../docs/spec/groups.md#commands)).
    pub fn move_card(&mut self, id: &str, target: &[String], side: &str) -> Result<(), String> {
        self.check_move(id, target, side)?;
        if self.placed(id, target, side) {
            return Ok(());
        }
        if side == "centre" && !self.is_group(&target[0]) {
            return self.exchange(id, &target[0]);
        }
        if side == "strip" {
            return Err(format!("card {id} cannot move to strip of {}", target[0]));
        }
        let op = format!("move to {side} of {}", target.join(", "));
        // The target is the node after the withdraw of the moving card: a cut or a run that holds it names the kids
        // that remain.
        let target: Vec<String> = target
            .iter()
            .filter(|card| {
                *card != id
                    && !self
                        .groups(card)
                        .is_some_and(|groups| groups.iter().any(|group| group == id))
            })
            .cloned()
            .collect();
        self.attempt(|tree| {
            let level = tree.parent(id);
            let lead = tree.leader(level.as_deref());
            let left = tree
                .grid
                .withdraw(id)
                .map_err(|error| format!("card {id} cannot {op}: {error}"))?;
            let (into, at, toward) = if side == "centre" {
                (
                    Some(target[0].clone()),
                    tree.members(Some(&target[0])),
                    "right",
                )
            } else {
                (tree.parent(&target[0]), target.clone(), side)
            };
            // A card that moves inside its own level keeps the leader mark of that level.
            if into != level || lead.as_deref() != Some(id) {
                tree.detach(level.as_deref(), id);
            }
            tree.grid
                .insert(&at, toward, &left)
                .map_err(|error| format!("card {id} cannot {op}: {error}"))?;
            if tree.leader(into.as_deref()).is_none() && !is_place(id) {
                tree.set_leader(into.as_deref(), Some(id));
            }
            // The group card that the card leaves is replaced by its one member after the insert, so a move beside it
            // lands beside it and the member takes its place.
            tree.collapse(level.as_deref())
        })
    }

    /// WEIGH of the layout library on the grid of the space: the kids of one cut that hold the ids of `weights` share their
    /// fractions in the ratio of the weights ([weights](../../../../packages/soksak/docs/layout.md#weights)). It is judged without
    /// the minimum, as a plan builds its tree on a copy of the plane, and the plan judges every card by the minimum
    /// ([planning an arrangement](../../../../docs/spec/cli.md#planning-an-arrangement)).
    pub fn weigh(&mut self, weights: &serde_json::Map<String, Value>) -> Result<(), String> {
        let (width, height) = (self.grid.min_width(), self.grid.min_height());
        self.attempt(|tree| {
            tree.grid.set_min_width(0.)?;
            tree.grid.set_min_height(0.)?;
            let weighed = tree.grid.weigh(weights);
            tree.grid.set_min_width(width)?;
            tree.grid.set_min_height(height)?;
            weighed
        })
    }

    /// `core.layout.balance`: gives every child of every cut an equal share, with each group card as one child; with
    /// `arrange` in a space without groups the even arrangement of the library replaces the arrangement and raises
    /// `lastCard` to the empty card that it adds
    /// ([card commands on a group card](../../../../docs/spec/groups.md#card-commands-on-a-group-card)).
    pub fn balance(&mut self, arrange: bool) -> Result<(), String> {
        let grouped = self.cards().iter().any(|id| self.is_group(id));
        self.attempt(|tree| {
            if arrange && !grouped {
                // The empty card takes the card id after the stored lastCard, so an ended id is not issued again.
                let next = format!("card-{}", tree.last + 1);
                if !tree.grid.arrange(&json!("even"), &json!({"id": next}))? {
                    return Err(
                        "the layout cannot balance: no equal grid keeps every card at its minimum size".into(),
                    );
                }
                let numbers = tree.grid.cards().iter().filter_map(|card| card_number(&card.id));
                tree.last = numbers.fold(tree.last, u64::max);
                return Ok(());
            }
            tree.grid
                .even()
                .map_err(|error| format!("the layout cannot balance: {error}"))
        })
    }

    /// `core.boundary.move`: moves the line `line` of `axis` toward `position` as a drag that ends there, across every
    /// group card, and stops at the last position at which no node is drawn below its minimum. Returns where the line
    /// stands.
    pub fn move_boundary(&mut self, axis: Axis, line: f64, position: f64) -> f64 {
        let at = self.grid.move_boundary(axis, line, position, false);
        self.reframe();
        at
    }

    /// `core.boundary.center`: moves the line `line` of `axis` to where the two innermost cards beside it are drawn at the
    /// same size, as a double click on its divider does, and leaves it where a card would be drawn below its minimum.
    /// Returns where the line stands.
    /// Sets the px size of the content card `id` on `axis` and gives the heads of the group cards their frames again; false, with
    /// nothing changed, for a card that the grid does not hold or a size that is no finite number from zero.
    pub fn set_size(&mut self, id: &str, axis: Axis, size: f64) -> bool {
        let sized = self.grid.set_size(id, Some(axis), Some(size));
        if sized {
            self.reframe();
        }
        sized
    }

    pub fn center_boundary(&mut self, axis: Axis, line: f64) -> f64 {
        let at = self.grid.center_boundary(axis, line);
        self.reframe();
        at
    }

    /// Arranges the fixed window sidebars of the grid with
    /// [arrange_window_sidebars](super::window_sidebars::arrange_window_sidebars) and gives the heads of the group cards
    /// their frames again, since the sidebars change the tree. Returns whether the plane changed; a refusal leaves the
    /// sidebars that stand.
    pub fn arrange_window_sidebars(
        &mut self,
        sides: WindowSides,
        records: &mut Map<String, Value>,
        initial: f64,
        least: f64,
    ) -> Result<bool, String> {
        let arranged = super::window_sidebars::arrange_window_sidebars(
            &mut self.grid,
            sides.order,
            sides.chosen,
            sides.shown,
            records,
            initial,
            least,
        );
        self.reframe();
        arranged
    }
}

/// The sides of the window sidebars of an arrangement: `order` the order in which they take the room of the plane,
/// `chosen` the sides that have a choice, and `shown` the sides whose switch is on.
#[derive(Clone, Copy)]
pub struct WindowSides<'a> {
    pub order: &'a [String],
    pub chosen: &'a [String],
    pub shown: &'a [String],
}
