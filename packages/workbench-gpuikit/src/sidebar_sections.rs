//! The sections of the drawn sidebars of the shown space ([sections](../../../docs/spec/plugins.md#sections)): the set that each
//! window sidebar and each side of a content card shows, its sections with their section surfaces `<space id>/<sidebar id>/<section
//! id>`, the selected tab of a `tabs` set, which the space stores, the status `core.sidebars` and the command
//! `core.sidebar.section.select`. The frame draws each sidebar from its [DrawnSidebar], and the placement holds a seat for each of its
//! section surfaces ([section seats](../../../docs/spec/native-surfaces.md#section-seats)).

use gpui_kit::{Pixels, Size};
use serde_json::{Map, Value, json};

use crate::{
    binder::Binder,
    cards::shown_cards,
    layout::{card_data, groups::GroupTree, sidebars::SIDES, tree::is_place},
    plugins::{Section, SectionHeight},
    settings_sets::side_name,
    shell::{Model, Screen},
};

/// The commands of the sections of a sidebar.
pub const SECTION_COMMANDS: [&str; 1] = ["core.sidebar.section.select"];

/// The report name under which the set of a sidebar records the rectangle that it draws in, keyed by the sidebar id.
pub const SET_RECT: &str = "core.sidebar";

/// The report name under which a shown section records the rectangle that it draws in, keyed by its section surface id, where the
/// question about a modified section stands ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
pub const SECTION_RECT: &str = "core.sidebar.section";

/// section_rect returns the bounds in the window of the section of the section surface surface that the last frame drew, or None.
pub fn section_rect(binder: &Binder, surface: &str) -> Option<gpui_kit::Bounds<Pixels>> {
    let rect = binder.reported(SECTION_RECT, surface)?;
    let at = |key: &str| rect[key].as_f64().map(|value| gpui_kit::px(value as f32));
    Some(gpui_kit::Bounds::new(
        gpui_kit::Point::new(at("x")?, at("y")?),
        Size::new(at("w")?, at("h")?),
    ))
}

/// DrawnSection is a section of the set of a drawn sidebar that a loaded plugin declares: its declaration, the plugin that declares
/// it, its section surface id and whether its surface reported changes that are not saved.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnSection {
    pub section: Section,
    pub plugin: String,
    pub surface_id: String,
    pub modified: bool,
}

impl DrawnSection {
    /// label returns the name that the section shows in its tab of a `tabs` set and in its caption: its name after the dot of a
    /// modified tab while its surface is modified ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub fn label(&self) -> String {
        match self.modified {
            true => format!("{} {}", card_data::MODIFIED_MARK, self.section.name),
            false => self.section.name.clone(),
        }
    }
}

/// ShownSet is the set that a sidebar shows: its id, its title and its layout, `list` or `tabs`.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownSet {
    pub id: String,
    pub title: String,
    pub layout: String,
}

/// DrawnSidebar is a sidebar of the shown space: its id, `left`, `right`, `top`, `bottom` or `<card>:<side>`, whether it is a window
/// sidebar, its side, the card and the active tab whose surface its sections follow, the plugin whose override chose the set of a
/// window sidebar, the set that it shows or None, the ids of the sections of that set in order, missing ones included, the sections
/// that loaded plugins declare, the selected tab of a `tabs` set, the status text of a card sidebar, whether the frame draws it,
/// which a switch off or a fullscreen card denies a window sidebar, and whether its sections show, which a folded side denies.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnSidebar {
    pub sidebar: String,
    pub window: bool,
    pub side: &'static str,
    pub card: Option<String>,
    pub surface: Option<String>,
    pub plugin: Option<String>,
    pub set: Option<ShownSet>,
    pub order: Vec<String>,
    pub sections: Vec<DrawnSection>,
    pub tab: Option<String>,
    pub status: Option<String>,
    pub drawn: bool,
    pub open: bool,
}

impl DrawnSidebar {
    /// tabs returns whether the set of the sidebar uses the `tabs` layout.
    pub fn tabs(&self) -> bool {
        self.set.as_ref().is_some_and(|set| set.layout == "tabs")
    }

    /// orientation returns `horizontal` for a top or bottom sidebar and `vertical` for a left or right one.
    pub fn orientation(&self) -> &'static str {
        match self.side {
            "top" | "bottom" => "horizontal",
            _ => "vertical",
        }
    }

    /// shows returns whether the frame shows the body of section: a drawn and open sidebar shows every section of a `list` set and
    /// the selected section of a `tabs` set; the seat of every other section is hidden.
    pub fn shows(&self, section: &DrawnSection) -> bool {
        self.drawn
            && self.open
            && (!self.tabs() || self.tab.as_deref() == Some(section.section.id.as_str()))
    }

    /// status returns the entry of the sidebar in `core.sidebars`, with rect, the rectangle of its set: a card sidebar reports its
    /// status text and its notice, and a window sidebar has neither member.
    pub fn status(&self, rect: Value) -> Value {
        let sections: Vec<Value> = self
            .sections
            .iter()
            .map(|drawn| {
                json!({
                    "id": drawn.section.id,
                    "name": drawn.section.name,
                    "surfaceId": drawn.surface_id,
                    "surface": self.surface,
                    "height": drawn.section.height.value(),
                    // The section view mounts by the placement of its seat, which the host reports (F1798-1-6).
                    "mounted": false,
                    "phase": null,
                    "error": null,
                    "clipped": false,
                })
            })
            .collect();
        let mut entry = json!({
            "sidebar": self.sidebar,
            "set": self.set.as_ref().map(|set| set.id.clone()),
            "layout": self.set.as_ref().map(|set| set.layout.clone()),
            "orientation": self.orientation(),
            "tab": if self.tabs() { json!(self.tab) } else { Value::Null },
            "card": self.card,
            "surface": self.surface,
            "placement": if self.window { "window" } else { "card" },
            "plugin": self.plugin,
            "side": if self.window { json!(self.side) } else { Value::Null },
            "rect": rect,
            "sections": sections,
        });
        if !self.window {
            entry["status"] = json!(self.status);
            entry["notice"] = Value::Null;
        }
        entry
    }
}

/// Focused is the focused content card of the shown space with its active tab and the plugin of that tab, which a window sidebar of
/// that plugin follows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Focused {
    card: Option<String>,
    tab: Option<String>,
    plugin: Option<String>,
}

impl Model {
    /// loaded_section returns the section id that a loaded plugin declares, with that plugin.
    pub(crate) fn loaded_section(&self, id: &str) -> Option<(&str, &Section)> {
        self.plugins.iter().find_map(|plugin| {
            plugin
                .sections
                .iter()
                .find(|section| section.id == id)
                .map(|section| (plugin.id.as_str(), section))
        })
    }

    /// stored_tab returns the selected tab that the shown space stores for sidebar.
    fn stored_tab(&self, sidebar: &str) -> Option<String> {
        let space = self.opened()?.active_space()?;
        space["layout"]["sidebars"][sidebar]["tab"]
            .as_str()
            .map(str::to_string)
    }

    /// shown_sidebar returns the sidebar of the space space that shows set: its sections, the loaded ones with their section surfaces,
    /// and the selected tab of a `tabs` set, the stored tab while the set holds it and else its first section.
    #[allow(clippy::too_many_arguments)]
    fn shown_sidebar(
        &self,
        space: &str,
        sidebar: String,
        (window, side): (bool, &'static str),
        (card, surface, plugin): (Option<String>, Option<String>, Option<String>),
        set: Option<&Value>,
        (drawn, open): (bool, bool),
    ) -> DrawnSidebar {
        let shown = set.map(|set| ShownSet {
            // default: the check of the stored sets requires the id of each set as text.
            id: set["id"].as_str().unwrap_or_default().to_string(),
            // default: the check of the stored sets requires the title of each set as text.
            title: set["title"].as_str().unwrap_or_default().to_string(),
            // default: the check of the stored sets requires the layout of each set as text.
            layout: set["layout"].as_str().unwrap_or_default().to_string(),
        });
        let order: Vec<String> = set
            .and_then(|set| set["sections"].as_array())
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        let sections: Vec<DrawnSection> = order
            .iter()
            .filter_map(|id| self.loaded_section(id))
            .map(|(plugin, section)| {
                let surface_id = format!("{space}/{sidebar}/{}", section.id);
                DrawnSection {
                    modified: self.modified.contains(&surface_id),
                    surface_id,
                    section: section.clone(),
                    plugin: plugin.to_string(),
                }
            })
            .collect();
        let tabs = shown.as_ref().is_some_and(|set| set.layout == "tabs");
        let tab = tabs
            .then(|| {
                let stored = self.stored_tab(&sidebar);
                stored
                    .filter(|tab| sections.iter().any(|drawn| drawn.section.id == *tab))
                    .or_else(|| sections.first().map(|drawn| drawn.section.id.clone()))
            })
            .flatten();
        let status = (!window)
            .then(|| {
                let title = shown.as_ref().map(|set| set.title.as_str());
                // default: each of the four sides has a side name.
                let name = side_name(side).unwrap_or_default();
                // default: a card side shows a set, as card_sides_at presents it.
                let title = title.unwrap_or_default();
                Some(format!("{name} 사이드바 · {title}"))
            })
            .flatten();
        DrawnSidebar {
            sidebar,
            window,
            side,
            card,
            surface,
            plugin,
            set: shown,
            order,
            sections,
            tab,
            status,
            drawn,
            open,
        }
    }

    /// focused returns the focused content card of tree with its active tab and the plugin of that tab.
    fn focused(&self, tree: &GroupTree) -> Focused {
        let id = self
            .opened()
            .and_then(|project| project.active_space())
            .and_then(|space| space["layout"]["focusedId"].as_str())
            .map(str::to_string);
        let Some(id) = id.filter(|id| tree.holds(id) && !tree.is_group(id) && !is_place(id)) else {
            return Focused::default();
        };
        let data = tree
            .grid()
            .card(&id)
            .and_then(|cell| cell.data.clone())
            // default: a card without data has no active tab.
            .unwrap_or(Value::Null);
        let active = card_data::active_tab(&data);
        Focused {
            card: Some(id),
            tab: active
                .as_ref()
                .and_then(|tab| tab["id"].as_str())
                .map(str::to_string),
            plugin: active
                .as_ref()
                .and_then(|tab| tab["plugin"].as_str())
                .map(str::to_string),
        }
    }

    /// window_sidebar returns the window sidebar of side in the space space, which the frame draws or not: the set of the link of the
    /// focused plugin to `window-<side>` goes before the general link of side, and a plugin that the window does not load chooses no
    /// set ([sections](../../../docs/spec/plugins.md#sections)). Its sections follow the focused tab while a plugin override applies.
    fn window_sidebar(
        &self,
        space: &str,
        side: &'static str,
        focused: &Focused,
        drawn: bool,
    ) -> DrawnSidebar {
        let links = self.applied("links").0;
        // default: the check of the applied settings requires links as a list, so another value links no set.
        let links = links.as_array().cloned().unwrap_or_default();
        let sets = self.sidebar_sets();
        let loaded = focused
            .plugin
            .as_deref()
            .filter(|plugin| self.plugins.iter().any(|loaded| loaded.id == *plugin));
        let place = format!("window-{side}");
        let over = loaded.and_then(|plugin| {
            links
                .iter()
                .find(|link| link["place"] == place.as_str() && link["plugin"] == plugin)
        });
        let general = || {
            links
                .iter()
                .find(|link| link["place"] == side && link["plugin"].is_null())
        };
        let (link, plugin) = match over {
            Some(link) => (Some(link), loaded.map(str::to_string)),
            None => (general(), None),
        };
        let set = link
            .and_then(|link| link["set"].as_str())
            .and_then(|id| sets.get(id));
        let (card, surface) = match plugin {
            Some(_) => (focused.card.clone(), focused.tab.clone()),
            None => (None, None),
        };
        self.shown_sidebar(
            space,
            side.to_string(),
            (true, side),
            (card, surface, plugin),
            set,
            (drawn, drawn),
        )
    }

    /// drawn_sidebars returns the sidebars of the shown space on the plane of the size plane in workbench order: the window sidebars
    /// and the sides of each content card that the plane draws, in the order of the cards and of the sides top, bottom, left and
    /// right, then each window sidebar of a side with a choice that the frame does not draw, because its switch is off or a fullscreen
    /// card hides it. A window that shows no work screen or no space, or has drawn no plane, has no sidebar.
    pub fn drawn_sidebars(&self, plane: Option<Size<Pixels>>) -> Result<Vec<DrawnSidebar>, String> {
        if self.screen() != Screen::Work {
            return Ok(Vec::new());
        }
        self.space_sidebars(plane)
    }

    /// space_sidebars returns the sidebars of the shown space as [drawn_sidebars](Self::drawn_sidebars) does, whatever screen the
    /// window shows in front of it, or none while the window shows no space or has drawn no plane.
    pub(crate) fn space_sidebars(
        &self,
        plane: Option<Size<Pixels>>,
    ) -> Result<Vec<DrawnSidebar>, String> {
        self.plane_sidebars(plane, false)
    }

    /// arranged_sidebars returns the sidebars of the shown space as [space_sidebars](Self::space_sidebars) does in the arrangement of
    /// the plane without its fullscreen card, so the sides of the cards that a fullscreen card hides keep their place in the workbench
    /// order.
    pub(crate) fn arranged_sidebars(
        &self,
        plane: Option<Size<Pixels>>,
    ) -> Result<Vec<DrawnSidebar>, String> {
        self.plane_sidebars(plane, true)
    }

    /// plane_sidebars returns the sidebars of the shown space in workbench order, of the arrangement without the fullscreen card when
    /// arranged is true.
    fn plane_sidebars(
        &self,
        plane: Option<Size<Pixels>>,
        arranged: bool,
    ) -> Result<Vec<DrawnSidebar>, String> {
        let space = self
            .opened()
            .and_then(|project| project.active_space())
            .and_then(|space| space["id"].as_str())
            .map(str::to_string);
        let (Some(space), Some(_)) = (space, plane) else {
            return Ok(Vec::new());
        };
        let tree = self.plane_tree(plane)?;
        let fullscreen = self.shown_fullscreen(&tree).filter(|_| !arranged);
        let focused = self.focused(&tree);
        let sets = self.sidebar_sets();
        let mut drawn = Vec::new();
        for (id, rect) in shown_cards(&tree, fullscreen.as_deref()) {
            if tree.is_group(&id) {
                continue;
            }
            if is_place(&id) {
                if let Some(side) = SIDES.into_iter().find(|side| *side == id) {
                    drawn.push(self.window_sidebar(&space, side, &focused, true));
                }
                continue;
            }
            let data = tree
                .grid()
                .card(&id)
                .and_then(|cell| cell.data.clone())
                // default: a card without data shows no side.
                .unwrap_or(Value::Null);
            let presented = self.card_sides_at(&tree, &id, (rect.w, rect.h))?;
            let active =
                card_data::active_tab(&data).and_then(|tab| tab["id"].as_str().map(str::to_string));
            for side in SIDES {
                let Some(shown) = presented.get(side) else {
                    continue;
                };
                let set = shown["set"].as_str().and_then(|set| sets.get(set));
                drawn.push(self.shown_sidebar(
                    &space,
                    format!("{id}:{side}"),
                    (false, side),
                    (Some(id.clone()), active.clone(), None),
                    set,
                    (true, shown["collapsed"] != true),
                ));
            }
        }
        for side in self.window_sidebar_sides() {
            let Some(side) = SIDES.into_iter().find(|known| *known == side) else {
                continue;
            };
            if !drawn
                .iter()
                .any(|sidebar| sidebar.window && sidebar.side == side)
            {
                drawn.push(self.window_sidebar(&space, side, &focused, false));
            }
        }
        Ok(drawn)
    }

    /// sidebars_status returns `core.sidebars`: each sidebar that the frame draws, with the rectangle of its set in the window as
    /// binder recorded it in the last frame, `{0, 0, 0, 0}` for the set of a folded side, which the frame does not lay out.
    pub fn sidebars_status(
        &self,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let sidebars = self.drawn_sidebars(plane)?;
        Ok(Value::Array(
            sidebars
                .iter()
                .filter(|sidebar| sidebar.drawn)
                .map(|sidebar| {
                    let rect = binder
                        .reported(SET_RECT, &sidebar.sidebar)
                        // default: the set of a folded side has no place, as the page reports the box of a set that it does not lay out.
                        .unwrap_or_else(|| json!({"x": 0., "y": 0., "w": 0., "h": 0.}));
                    sidebar.status(rect)
                })
                .collect(),
        ))
    }

    /// section_command runs `core.sidebar.section.select {sidebar, section}` on the shown space on the plane of the size plane: the
    /// selected tab of a drawn sidebar of a `tabs` set becomes section, which the space stores in `sidebars`
    /// ([persistence](../../../docs/spec/projects.md#persistence)). A sidebar that is not drawn, a section that it does not hold and
    /// a sidebar of a `list` set are refused and change nothing.
    pub fn section_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        match command {
            "core.sidebar.section.select" => {}
            _ => return Err(format!("{command} is no command of a sidebar section")),
        }
        // default: the declared schema requires sidebar and section as texts, and the empty text names no sidebar.
        let text = |key: &str| params[key].as_str().unwrap_or_default().to_string();
        let (sidebar, section) = (text("sidebar"), text("section"));
        let sidebars = self.drawn_sidebars(plane)?;
        let held = sidebars
            .iter()
            .find(|drawn| drawn.drawn && drawn.sidebar == sidebar)
            .ok_or_else(|| format!("no sidebar {sidebar} is drawn"))?;
        if !held
            .sections
            .iter()
            .any(|drawn| drawn.section.id == section)
        {
            return Err(format!("sidebar {sidebar} has no section {section}"));
        }
        if !held.tabs() {
            return Err(format!("sidebar {sidebar} does not use the tabs layout"));
        }
        let layout = self.shown_layout_mut()?;
        if !layout["sidebars"].is_object() {
            layout["sidebars"] = Value::Object(Map::new());
        }
        layout["sidebars"][sidebar.as_str()] = json!({ "tab": section });
        Ok(Value::Null)
    }
}

/// height_of returns the height of a section body in a `list` set: the points of a section with a number, or None for a fill section.
pub fn height_of(section: &Section) -> Option<f32> {
    match section.height {
        SectionHeight::Points(points) => Some(points as f32),
        SectionHeight::Fill => None,
    }
}
