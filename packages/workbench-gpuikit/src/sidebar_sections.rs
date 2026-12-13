//! The sections of the drawn sidebars of the shown space ([sections](../../../docs/spec/plugins.md#sections)): the set that each
//! window sidebar and each side of a content card shows, its sections with their section surfaces `<space id>/<sidebar id>/<section
//! id>`, the selected tab of a `tabs` set, which the space stores, the status `core.sidebars` and the command
//! `core.sidebar.section.select`. The frame draws each sidebar from its [DrawnSidebar], and the placement holds a seat for each of its
//! section surfaces ([section seats](../../../docs/spec/native-surfaces.md#section-seats)).

use gpui_kit::{Pixels, Size};
use serde_json::{Map, Value, json};

use crate::{
    binder::Binder,
    cards::{shown_cards, shown_places},
    layout::{card_data, groups::GroupTree, sidebars::SIDES, tree::is_place},
    placement::Held,
    plugins::{Section, SectionHeight},
    settings_sets::side_name,
    shell::{Model, Screen},
};

/// The commands of the sections of a sidebar.
pub const SECTION_COMMANDS: [&str; 1] = ["core.sidebar.section.select"];

/// The report name under which the set of a sidebar records the rectangle that it draws in, keyed by the sidebar id.
pub const SET_RECT: &str = "core.sidebar";

/// DrawnSection is a section of the set of a drawn sidebar that a loaded plugin declares: its declaration, the plugin that declares
/// it and its section surface id.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnSection {
    pub section: Section,
    pub plugin: String,
    pub surface_id: String,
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
/// that loaded plugins declare, the selected tab of a `tabs` set, whether the frame draws it,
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

    /// status returns the entry of the sidebar in `core.sidebars`, with rect, the rectangle of its set, and state, the state of a
    /// section surface by its id, or None for a surface that does not exist.
    pub fn status(
        &self,
        rect: Value,
        state: &dyn Fn(&str) -> Option<Result<(), String>>,
    ) -> Value {
        let sections: Vec<Value> = self
            .sections
            .iter()
            .map(|drawn| {
                let state = state(&drawn.surface_id);
                let phase = state.as_ref().map(|state| match state {
                    Err(_) => "error",
                    Ok(()) => "ready",
                });
                json!({
                    "id": drawn.section.id,
                    "name": drawn.section.name,
                    "surfaceId": drawn.surface_id,
                    "surface": self.surface,
                    "height": drawn.section.height.value(),
                    "mounted": state == Some(Ok(())),
                    "phase": phase,
                    "error": state.and_then(Result::err),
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
        // No sidebar draws a status line, so no entry has a status or a notice field
        // ([override context](../../../docs/spec/external-sidebars.md#override-context-and-rail-border)).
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
    fn loaded_section(&self, id: &str) -> Option<(&str, &Section)> {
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
            .map(|(plugin, section)| DrawnSection {
                surface_id: format!("{space}/{sidebar}/{}", section.id),
                section: section.clone(),
                plugin: plugin.to_string(),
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

    /// window_set_sides returns the sides of [Model::window_sidebar_sides] whose links give a set for the focused card of the shown
    /// space: only those hold a window sidebar, so a side of no set takes no room of the plane and draws nothing
    /// ([fixed placement](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).
    pub fn window_set_sides(&self, plane: Option<Size<Pixels>>) -> Result<Vec<String>, String> {
        let space = self
            .opened()
            .and_then(|project| project.active_space())
            .and_then(|space| space["id"].as_str())
            .map(str::to_string);
        let Some(space) = space else {
            return Ok(Vec::new());
        };
        let tree = self.plane_tree(plane)?;
        let focused = self.focused(&tree);
        Ok(self
            .window_sidebar_sides()
            .into_iter()
            .filter(|side| {
                SIDES
                    .into_iter()
                    .find(|known| known == side)
                    .is_some_and(|side| self.window_sidebar(&space, side, &focused, false).set.is_some())
            })
            .collect())
    }

    /// drawn_sidebars returns the sidebars of the shown space on the plane of the size plane in workbench order: the window sidebars
    /// and the sides of each content card that the plane draws, in the order of the cards and of the sides top, bottom, left and
    /// right, then each window sidebar of a side with a set that the frame does not draw, because its switch is off or a fullscreen
    /// card hides it. A window that shows no work screen or no space, or has drawn no plane, has no sidebar.
    pub fn drawn_sidebars(&self, plane: Option<Size<Pixels>>) -> Result<Vec<DrawnSidebar>, String> {
        let space = self
            .opened()
            .and_then(|project| project.active_space())
            .and_then(|space| space["id"].as_str())
            .map(str::to_string);
        let (Some(space), Some(_)) = (space.filter(|_| self.screen() == Screen::Work), plane)
        else {
            return Ok(Vec::new());
        };
        let tree = self.plane_tree(plane)?;
        let fullscreen = self.shown_fullscreen(&tree);
        let focused = self.focused(&tree);
        let sets = self.sidebar_sets();
        let mut drawn = Vec::new();
        for (id, _) in shown_places(&tree, fullscreen.as_deref()) {
            if let Some(side) = SIDES.into_iter().find(|side| *side == id) {
                drawn.push(self.window_sidebar(&space, side, &focused, true));
            }
        }
        for (id, rect) in shown_cards(&tree, fullscreen.as_deref()) {
            if tree.is_group(&id) {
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
        for side in self.window_set_sides(plane)? {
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
    /// binder recorded it in the last frame, `{0, 0, 0, 0}` for the set of a folded side, which the frame does not lay out. The view of
    /// a section is mounted from the placement that declared its composition to the host, as held states, until it stops, and a spec
    /// section from the load of its spec.
    pub fn sidebars_status(
        &self,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
        held: &Held,
    ) -> Result<Value, String> {
        let sidebars = self.drawn_sidebars(plane)?;
        let state = |id: &str| match self.spec_surfaces.get(id) {
            Some((_, error)) => Some(error.clone().map_or(Ok(()), Err)),
            None => held.declared.contains(id).then(|| {
                self.stopped_view(id)
                    .map_or(Ok(()), |reason| Err(reason.to_string()))
            }),
        };
        Ok(Value::Array(
            sidebars
                .iter()
                .filter(|sidebar| sidebar.drawn)
                .map(|sidebar| {
                    let rect = binder
                        .reported(SET_RECT, &sidebar.sidebar)
                        // default: the set of a folded side has no place, as the page reports the box of a set that it does not lay out.
                        .unwrap_or_else(|| json!({"x": 0., "y": 0., "w": 0., "h": 0.}));
                    sidebar.status(rect, &state)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_section_is_mounted_when_its_surface_spec_mounted() {
        let sidebar = DrawnSidebar {
            sidebar: "main:right".into(),
            window: false,
            side: "right",
            card: Some("main".into()),
            surface: Some("tab-room".into()),
            plugin: None,
            set: Some(ShownSet {
                id: "clubhouse.room".into(),
                title: "Room".into(),
                layout: "list".into(),
            }),
            order: vec!["clubhouse.members".into()],
            sections: vec![DrawnSection {
                section: Section {
                    id: "clubhouse.members".into(),
                    name: "Members".into(),
                    composition: json!({"kind": "spec", "ui": "members"}),
                    height: SectionHeight::Fill,
                    caption: false,
                },
                plugin: "clubhouse".into(),
                surface_id: "spc-1/main:right/clubhouse.members".into(),
            }],
            tab: None,
            drawn: true,
            open: true,
        };
        let ready = sidebar.status(json!({}), &|_| Some(Ok(())));
        assert_eq!(ready["sections"][0]["mounted"], true);
        assert_eq!(ready["sections"][0]["phase"], "ready");
        assert_eq!(ready["sections"][0]["error"], Value::Null);

        let failed = sidebar.status(json!({}), &|_| Some(Err("spec unavailable".to_string())));
        assert_eq!(failed["sections"][0]["mounted"], false);
        assert_eq!(failed["sections"][0]["phase"], "error");
        assert_eq!(failed["sections"][0]["error"], "spec unavailable");
    }
}

pub fn height_of(section: &Section) -> Option<f32> {
    match section.height {
        SectionHeight::Points(points) => Some(points as f32),
        SectionHeight::Fill => None,
    }
}
