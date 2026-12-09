//! The fixed window sidebars of the shown space ([fixed placement and persistence](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)):
//! after each frame the window arranges the sidebars of the sides that have a choice and whose switch is on in the order of
//! `sidebarOrder`, at the size of the plane that the frame drew, and stores the layout and the size records of `windowSidebars`
//! of the space when the arrangement changed them.

use gpui_kit::{Pixels, Size};
use serde_json::{Map, Value, json};
use soksak_sok::json_write::json_number;

use crate::{
    layout::{groups::WindowSides, window_sidebars::SIDES},
    shell::{Model, Project, Screen},
};

/// WindowSidebars holds the inputs of the last arrangement that the layout refused: the stored layout of the space after the refusal,
/// the plane and the settings that the arrangement read. The layout of a gpuikit window is read from its stored form at each
/// arrangement, so the refusal of the same inputs is kept here and not attempted again, as the layout library does not attempt a dock
/// that the same plane state already refused.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowSidebars {
    refused: Option<Value>,
}

impl Model {
    /// window_sidebar_sides returns the sides that have a choice, a general link of the side or a plugin window link of the side, in
    /// the order left, right, top, bottom ([declaration and choices](../../../docs/spec/external-sidebars.md#declaration-and-choices)).
    pub fn window_sidebar_sides(&self) -> Vec<String> {
        let links = self.applied("links").0;
        // default: the check of the stored sets and links (settings_sets::check) requires links as a list.
        let links = links.as_array().cloned().unwrap_or_default();
        SIDES
            .iter()
            .filter(|side| {
                links.iter().any(|link| {
                    link["place"] == **side || link["place"] == format!("window-{side}")
                })
            })
            .map(|side| side.to_string())
            .collect()
    }

    /// window_sidebar_order returns `sidebarOrder`, the order in which the sidebars of the sides take the room of the plane.
    pub fn window_sidebar_order(&self) -> Vec<String> {
        self.applied("sidebarOrder")
            .0
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    }

    /// arrange_window_sidebars arranges the window sidebars of the shown space on the plane of the size plane that the last frame drew
    /// and stores its layout and its size records when they changed, and returns whether they changed. A window that shows no work
    /// screen, has drawn no plane or shows a project without a space arranges nothing. An arrangement that fails stores the sidebars that stand, fails with its error,
    /// and is not attempted again while the stored layout, the plane and the settings that it reads stay the same, so the window
    /// shows the error once.
    pub fn arrange_window_sidebars(&mut self, plane: Option<Size<Pixels>>) -> Result<bool, String> {
        // A project without a space has no plane that holds a sidebar.
        let spaced = self.opened().and_then(Project::active_space).is_some();
        let Some(plane) = plane.filter(|_| self.screen() == Screen::Work && spaced) else {
            return Ok(false);
        };
        let before = self.arrangement_inputs(plane)?;
        if self.window_sidebars.refused.as_ref() == Some(&before) {
            return Ok(false);
        }
        let arranged = self.arrange_shown(plane);
        let after = self.arrangement_inputs(plane)?;
        self.window_sidebars.refused = arranged.is_err().then_some(after);
        arranged
    }

    /// arrangement_inputs returns what an arrangement of the window sidebars on a plane of the size plane reads: the stored layout of
    /// the shown space, the plane and the settings of the sidebars.
    fn arrangement_inputs(&mut self, plane: Size<Pixels>) -> Result<Value, String> {
        let mut inputs = Map::new();
        for key in INPUTS {
            inputs.insert(key.to_string(), self.applied(key).0);
        }
        inputs.insert("layout".into(), self.shown_layout_mut()?.clone());
        inputs.insert("plane".into(), plane_inputs(plane)?);
        Ok(Value::Object(inputs))
    }

    /// arrange_shown arranges the window sidebars of the shown space on a plane of the size plane and stores what changed.
    fn arrange_shown(&mut self, plane: Size<Pixels>) -> Result<bool, String> {
        let mut tree = self.plane_tree(Some(plane))?;
        let order = self.window_sidebar_order();
        let chosen = self.window_sidebar_sides();
        let shown: Vec<String> = SIDES
            .iter()
            .filter(|side| self.applied(side).0 == true)
            .map(|side| side.to_string())
            .collect();
        let number = |key: &str| {
            self.applied(key)
                .0
                .as_f64()
                .ok_or_else(|| format!("the setting {key} is no number"))
        };
        let (initial, least) = (number("sidebarWidth")?, number("sidebarMinWidth")?);
        let mut records = match &self.shown_layout_mut()?["windowSidebars"] {
            Value::Null => Map::new(),
            Value::Object(records) => records.clone(),
            other => {
                return Err(format!(
                    "the layout stores windowSidebars {other}, which is no object"
                ));
            }
        };
        let sides = WindowSides {
            order: &order,
            chosen: &chosen,
            shown: &shown,
        };
        let arranged = tree.arrange_window_sidebars(sides, &mut records, initial, least);
        // A refused arrangement leaves the sidebars that stand, which the layout keeps.
        if !matches!(arranged, Ok(false)) {
            self.store_layout(&tree, &[])?;
        }
        let layout = self.shown_layout_mut()?;
        // A layout without size records holds none, as an empty record set does.
        let recorded = match &layout["windowSidebars"] {
            Value::Object(stored) => *stored != records,
            _ => !records.is_empty(),
        };
        let records = Value::Object(records);
        if recorded {
            layout["windowSidebars"] = records;
        }
        arranged.map(|moved| moved || recorded)
    }
}

/// INPUTS are the settings that an arrangement of the window sidebars reads.
const INPUTS: [&str; 8] = [
    "sidebarOrder",
    "links",
    "left",
    "right",
    "top",
    "bottom",
    "sidebarWidth",
    "sidebarMinWidth",
];

/// SidebarHead is what the head of a window sidebar shows: the number of its side in `sidebarOrder` counted from 1, the title of the
/// set that it shows or the side name without a set, and the layout word of the set, Tabs or List, or None without a set
/// ([sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)).
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarHead {
    pub number: usize,
    pub title: String,
    pub badge: Option<&'static str>,
}

impl Model {
    /// window_sidebar_head returns the head of the window sidebar of side, which shows the set of the general link of side. A side
    /// that `sidebarOrder` does not name, an unknown side and a link to a set that the sets do not hold are refused.
    pub fn window_sidebar_head(&self, side: &str) -> Result<SidebarHead, String> {
        let number = self
            .window_sidebar_order()
            .iter()
            .position(|known| known == side)
            .ok_or_else(|| format!("sidebarOrder names no side {side}"))?
            + 1;
        let links = self.applied("links").0;
        let general = links
            .as_array()
            .into_iter()
            .flatten()
            .find(|link| link["place"] == side && link["plugin"].is_null());
        let Some(id) = general.map(|link| &link["set"]) else {
            return Ok(SidebarHead {
                number,
                title: crate::settings_sets::side_name(side)?.to_string(),
                badge: None,
            });
        };
        let sets = self.applied("sets").0;
        let set = sets
            .as_array()
            .into_iter()
            .flatten()
            .find(|set| set["id"] == *id)
            .ok_or_else(|| {
                format!("the window sidebar {side} links the set {id}, which no set holds")
            })?;
        // The check of the stored sets requires the title of each set as text, and its layout as tabs or list.
        Ok(SidebarHead {
            number,
            // default: the check of the stored sets requires the title of each set as text.
            title: set["title"].as_str().unwrap_or_default().to_string(),
            badge: Some(match set["layout"].as_str() {
                Some("tabs") => "탭",
                _ => "목록",
            }),
        })
    }
}

/// plane_inputs returns the plane of an arrangement as its inputs carry it, `[width, height]`, or the refusal of a size that JSON
/// cannot carry with its path, `plane[0]` or `plane[1]`.
pub fn plane_inputs(plane: Size<Pixels>) -> Result<Value, String> {
    Ok(json!([
        json_number("plane[0]", f32::from(plane.width))?,
        json_number("plane[1]", f32::from(plane.height))?,
    ]))
}
