//! The sidebars of a content card ([example model](../../../docs/spec/example-model.md#example-model)): the commands
//! `core.card.sidebar.set`, `toggle`, `size` and `show` store the choice of a side in the card data, and the presentation of the
//! sides in the rectangle of the card is what `core.grid` reports in `sidebars`. The library of the layout holds the rules of the
//! choice and of the presentation ([sidebars](layout/sidebars.rs)), which the page and mygo run as well.

use gpui_kit::{Pixels, Size};
use serde_json::{Map, Value, json};

use crate::{
    card_commands::{card_data_of, card_node_mut},
    declarations::declarations,
    layout::{
        card_data,
        groups::GroupTree,
        sidebars::{self, CardMetrics, SIDES, Sets, SidebarSizes},
        tree::is_place,
    },
    settings_sets::side_name,
    shell::Model,
};

/// The commands of the card sidebars.
pub const SIDEBAR_COMMANDS: [&str; 4] = [
    "core.card.sidebar.set",
    "core.card.sidebar.toggle",
    "core.card.sidebar.size",
    "core.card.sidebar.show",
];

impl Model {
    /// sidebar_sizes returns the declared size of a card sidebar and its bounds, the settings `sidebarWidth`, `sidebarMinWidth` and
    /// `sidebarMaxWidth`.
    fn sidebar_sizes(&self) -> Result<SidebarSizes, String> {
        let number = |key: &str| {
            self.applied(key)
                .0
                .as_f64()
                .ok_or_else(|| format!("the setting {key} is no number"))
        };
        Ok(SidebarSizes {
            size: number("sidebarWidth")?,
            min: number("sidebarMinWidth")?,
            max: number("sidebarMaxWidth")?,
        })
    }

    /// sidebar_sets returns the sets of the applied settings by id.
    pub(crate) fn sidebar_sets(&self) -> Sets {
        self.applied("sets")
            .0
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|set| Some((set["id"].as_str()?.to_string(), set.clone())))
            .collect()
    }

    /// linked_set returns the set that the plugin of the active tab of data links to the side of a card, `card-<side>`, or None.
    fn linked_set(&self, data: &Value, side: &str, sets: &Sets) -> Option<Value> {
        let plugin = card_data::active_tab(data)?["plugin"].as_str()?.to_string();
        let place = format!("card-{side}");
        let links = self.applied("links").0;
        let link = links
            .as_array()?
            .iter()
            .find(|link| link["place"] == place.as_str() && link["plugin"] == plugin.as_str())?;
        sets.get(link["set"].as_str()?).cloned()
    }

    /// card_sides returns the presentation of the sides that the content card id of tree shows, `{side: {set, size, collapsed,
    /// requestedCollapsed, autoCollapsed, collapseReason, shownSize}}`, in its rectangle of the plane.
    pub fn card_sides(&self, tree: &GroupTree, id: &str) -> Result<Map<String, Value>, String> {
        let rect = tree
            .rect(id)
            .ok_or_else(|| format!("card {id} has no sidebar presentation geometry"))?;
        self.card_sides_at(tree, id, (rect.w, rect.h))
    }

    /// card_sides_at returns the presentation of the sides that the content card id of tree shows in a card of the size size, width
    /// by height in points, as [Model::card_sides] reports it.
    pub(crate) fn card_sides_at(
        &self,
        tree: &GroupTree,
        id: &str,
        size: (f64, f64),
    ) -> Result<Map<String, Value>, String> {
        let data = card_data_of(tree, id);
        // A card without data shows no side, as the page reports it.
        if data.is_null() {
            return Ok(Map::new());
        }
        let (sizes, sets) = (self.sidebar_sizes()?, self.sidebar_sets());
        let mut requested = Map::new();
        for side in SIDES {
            let linked = self.linked_set(&data, side, &sets);
            if let Some(current) =
                sidebars::effective_sidebar(id, &data, side, sizes, linked.as_ref(), &sets)?
            {
                requested.insert(side.to_string(), current);
            }
        }
        let d = declarations();
        let border = match self.look()? {
            Some(applied) => f64::from(f32::from(applied.palette()?.bw)),
            None => return Err(format!("card {id} has no sidebar presentation geometry")),
        };
        let metrics = CardMetrics {
            width: size.0,
            height: size.1,
            header: f64::from(f32::from(d.length("head-h"))),
            footer: f64::from(f32::from(d.length("foot-h"))),
            border,
            divider: f64::from(f32::from(d.length("divider"))),
            minimum_width: tree.grid().min_width(),
            minimum_height: tree.grid().min_height(),
            sidebar_minimum: sizes.min,
        };
        // default: a card that no side was operated on prefers top and left, the first sides of their axes.
        let prefer = self.operated.get(id).cloned().unwrap_or_default();
        sidebars::present_sidebars(&requested, metrics, &prefer)
    }

    /// drawn_sides returns the sides that the content card id of tree draws in a card of the size size, width by height in points
    /// ([example model](../../../docs/spec/example-model.md#example-model)): each presented side in the order top, bottom, left,
    /// right with its extent in the card, the shown size of an open side or the divider of a folded one, and the text of its status
    /// line, the side title (the side, its sidebar label and the set title); the text of the content footer that names the sides folded for lack of space, `<sides>
    /// followed by the folded-sides label`, or None without such a side; and the bounds of the size of a side.
    pub fn drawn_sides(
        &self,
        tree: &GroupTree,
        id: &str,
        size: (f64, f64),
    ) -> Result<DrawnSides, String> {
        let presented = self.card_sides_at(tree, id, size)?;
        let (sizes, sets) = (self.sidebar_sizes()?, self.sidebar_sets());
        let divider = f64::from(f32::from(declarations().length("divider")));
        let mut sides = Vec::new();
        let mut space_folded = Vec::new();
        for side in SIDES {
            let Some(shown) = presented.get(side) else {
                continue;
            };
            let name = side_name(side)?;
            let flag = |member: &str| shown[member] == true;
            if flag("autoCollapsed") && !flag("requestedCollapsed") {
                space_folded.push(name);
            }
            let set = shown["set"].as_str().and_then(|set| sets.get(set));
            let title = set.and_then(|set| set["title"].as_str()).ok_or_else(|| {
                format!("card {id}: the {side} sidebar shows no set with a title")
            })?;
            let folded = flag("collapsed");
            let extent = match folded {
                true => divider,
                false => shown["shownSize"].as_f64().ok_or_else(|| {
                    format!("card {id}: the open {side} sidebar has no shown size")
                })?,
            };
            sides.push(DrawnSide {
                side,
                name,
                folded,
                auto: flag("autoCollapsed"),
                extent,
                status: format!("{name} 사이드바 · {title}"),
            });
        }
        let fold = (!space_folded.is_empty())
            .then(|| format!("{} 사이드바: 공간 부족으로 접힘", space_folded.join("·")));
        Ok(DrawnSides {
            sides,
            fold,
            limits: (sizes.min, sizes.max),
        })
    }

    /// operate records side as the side of its axis that was operated last on the card id.
    fn operate(&mut self, id: &str, side: &str) {
        let axis = match side {
            "left" | "right" => "width",
            _ => "height",
        };
        self.operated
            .entry(id.to_string())
            .or_default()
            .insert(axis.to_string(), json!(side));
    }

    /// sidebar_command runs a command of [SIDEBAR_COMMANDS] on the content card `card` of the shown space on the plane of the size
    /// plane, stores the card data that it changed and answers null; a command that changes nothing stores nothing.
    pub fn sidebar_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        // The declared schema of each command requires card and side as texts, so a missing one reads as the empty text, which the
        // checks below refuse.
        // default: a member that is no text reads as the empty text, which no card, side or set is.
        let text = |key: &str| params[key].as_str().unwrap_or_default().to_string();
        let (id, side) = (text("card"), text("side"));
        let tree = self.plane_tree(plane)?;
        if !tree.holds(&id) || is_place(&id) {
            return Err(format!("no card {id}"));
        }
        let mut data = card_data_of(&tree, &id);
        let (sizes, sets) = (self.sidebar_sizes()?, self.sidebar_sets());
        let linked = self.linked_set(&data, &side, &sets);
        let presented = || self.card_sides(&tree, &id);
        let missing = || format!("card {id} has no {side} sidebar");
        match command {
            "core.card.sidebar.set" => {
                sidebars::set_sidebar(&id, &mut data, &side, &text("set"), &sets)?;
            }
            "core.card.sidebar.toggle" => {
                let shown = presented()?.get(&side).cloned().ok_or_else(missing)?;
                // default: a presented side reports collapsed.
                let collapsed = shown["collapsed"].as_bool().unwrap_or_default();
                self.operate(&id, &side);
                sidebars::toggle_sidebar(
                    &id,
                    &mut data,
                    &side,
                    sizes,
                    linked.as_ref(),
                    &sets,
                    collapsed,
                )?;
            }
            "core.card.sidebar.show" => {
                let shown = presented()?.get(&side).cloned().ok_or_else(missing)?;
                let wanted = params["shown"]
                    .as_bool()
                    .ok_or("shown must be true or false")?;
                // A side whose requested state already holds changes nothing.
                if shown["requestedCollapsed"] == !wanted {
                    return Ok(Value::Null);
                }
                self.operate(&id, &side);
                // The toggle stores the fold opposite to the state it is given, so the state given is the fold that shown leaves.
                sidebars::toggle_sidebar(
                    &id,
                    &mut data,
                    &side,
                    sizes,
                    linked.as_ref(),
                    &sets,
                    wanted,
                )?;
            }
            "core.card.sidebar.size" => {
                // default: a size that is no number reads as NaN, which the bounds of the library refuse.
                let size = params["size"].as_f64().unwrap_or(f64::NAN);
                self.operate(&id, &side);
                sidebars::size_sidebar(&id, &mut data, &side, size, sizes, linked.as_ref(), &sets)?;
            }
            _ => return Err(format!("{command} is no command of a card sidebar")),
        }
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], &id)
            .ok_or_else(|| format!("card {id} is not in the stored layout"))?;
        node["data"] = data;
        Ok(Value::Null)
    }
}

/// DrawnSide is a side that a content card draws: its side and the name of the side, whether it is folded and whether for lack of space, its extent in the
/// card in points, and the text of its status line.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnSide {
    pub side: &'static str,
    pub name: &'static str,
    pub folded: bool,
    pub auto: bool,
    pub extent: f64,
    pub status: String,
}

/// DrawnSides are the sides that a content card draws ([Model::drawn_sides]): the sides, the text of the content footer of the sides
/// folded for lack of space, and the minimum and the maximum size of a side.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnSides {
    pub sides: Vec<DrawnSide>,
    pub fold: Option<String>,
    pub limits: (f64, f64),
}

impl DrawnSides {
    /// side returns the drawn side side, or None when the card draws no such side.
    pub fn side(&self, side: &str) -> Option<&DrawnSide> {
        self.sides.iter().find(|drawn| drawn.side == side)
    }
}
