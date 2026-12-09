//! The text size of the window ([text size](../../../docs/spec/text-size.md)): the scope is the place that the pointer pressed last,
//! the focused card of the shown space until then, and the frame when the window shows no focused card. `core.text.larger`,
//! `core.text.smaller` and `core.text.reset` move the factor of the scope along the text size steps: the frame factor is the common
//! setting `textSize`, which the settings write stores, and a card factor is `textSize` in the layout data of the content card, which
//! is saved with the space. A group card is no scope, because its data is exactly its name and its leader, and a place of a window
//! sidebar is no scope, because a section is in no card; a press on them is a press inside the plane that no card takes.

use std::collections::HashMap;

use serde_json::{Value, json};
use soksak_sok::json_write::Finite;

use crate::{
    card_commands::card_node_mut,
    declarations::declarations,
    layout::{card_data::card_text_size, state::read_state, tree::is_place},
    shell::{Model, Screen, SettingChange},
    tab_overlays::cards_of,
};

/// TEXT_COMMANDS are the commands that change the factor of the scope.
pub const TEXT_COMMANDS: [&str; 3] = ["core.text.larger", "core.text.smaller", "core.text.reset"];

/// Pressed is the place that the pointer pressed last: the frame, or a content card of a space of a project.
#[derive(Clone, Debug, PartialEq)]
pub enum Pressed {
    Frame,
    Card {
        project: String,
        space: String,
        card: String,
    },
}

/// Scope is the place whose factor the text commands change: the frame or the content card of the shown space.
#[derive(Clone, Debug, PartialEq)]
pub enum Scope {
    Frame,
    Card(String),
}

/// ViewScale is the text scale that the view of a surface read last, with the generation of its document and whether it follows
/// the changes of its scale through `runtime.textSize.on` ([rendering](../../../docs/spec/text-size.md#rendering)).
#[derive(Clone, Debug, PartialEq)]
pub struct ViewScale {
    pub generation: u64,
    pub scale: f64,
    pub follows: bool,
}

/// ViewScales holds the scale of each view by its surface, and the error of the last follow that failed, which the window shows
/// once.
#[derive(Debug, Default)]
pub struct ViewScales {
    pub views: HashMap<String, ViewScale>,
    pub failed: Option<String>,
}

impl Model {
    /// press_frame makes the frame the scope, for a press on the frame outside the plane.
    pub fn press_frame(&mut self) {
        self.pressed = Some(Pressed::Frame);
    }

    /// press_card makes the content card id of the shown space the scope, for a press on that card. A press on a place of a window
    /// sidebar leaves the scope as it is.
    pub fn press_card(&mut self, id: &str) {
        if is_place(id) {
            return;
        }
        if let Some((project, space)) = self.shown_space() {
            self.pressed = Some(Pressed::Card {
                project,
                space,
                card: id.to_string(),
            });
        }
    }

    /// forget_left_press ends a press on a card whose card left the layout or whose space the window does not show, so the focused
    /// card is the scope again; a shown frame judges this after each frame.
    pub fn forget_left_press(&mut self) {
        if matches!(self.pressed, Some(Pressed::Card { .. })) && self.pressed_card().is_none() {
            self.pressed = None;
        }
    }

    /// text_scope returns the scope: the frame or the card that the pointer pressed last, else the focused card of the shown space,
    /// else the frame.
    pub fn text_scope(&self) -> Scope {
        match (&self.pressed, self.pressed_card()) {
            (Some(Pressed::Frame), _) => Scope::Frame,
            (_, Some(card)) => Scope::Card(card),
            _ => self
                .focused_content_card()
                .map_or(Scope::Frame, Scope::Card),
        }
    }

    /// text_status returns the status `core.text`: the scope, the frame factor and the factor of each content card of the shown
    /// space.
    pub fn text_status(&self) -> Result<Value, String> {
        let scope = match self.text_scope() {
            Scope::Frame => json!({"kind": "frame"}),
            Scope::Card(card) => json!({"kind": "card", "card": card}),
        };
        let cards: serde_json::Map<String, Value> = self
            .content_factors()?
            .into_iter()
            .map(|(id, factor)| {
                let factor = Finite::at(&format!("core.text.cards.{id}"), factor)?;
                Ok((id, json!(factor)))
            })
            .collect::<Result<_, String>>()?;
        let frame = Finite::at("core.text.frame", self.frame_factor()?)?;
        Ok(json!({"scope": scope, "frame": frame, "cards": cards}))
    }

    /// text_change runs the text command command on the scope. A card factor changes in the layout data of the card at once and
    /// answers None; the frame factor answers the change of the common setting `textSize` that the settings write stores, or None
    /// when the factor stays, as enlarging at the largest step does.
    pub fn text_change(&mut self, command: &str) -> Result<Option<SettingChange>, String> {
        match self.text_scope() {
            Scope::Frame => {
                let current = self.frame_factor()?;
                let next = step(command, current)?;
                if next == current {
                    return Ok(None);
                }
                let value = Finite::at("textSize", next)?;
                self.setting_change(&json!({"key": "textSize", "value": value}))
                    .map(Some)
            }
            Scope::Card(card) => {
                let layout = self.shown_layout_mut()?;
                let node = card_node_mut(&mut layout["state"]["root"], &card)
                    .ok_or_else(|| format!("card {card} is not in the stored layout"))?;
                let next = step(command, card_text_size(&node["data"]))?;
                node["data"]["textSize"] =
                    json!(Finite::at(&format!("card {card} textSize"), next)?);
                Ok(None)
            }
        }
    }

    /// surface_text_size returns the text scale of the view of surface in the shown space ([rendering](../../../docs/spec/text-size.md#rendering)):
    /// the frame factor for a section of sections, the section surfaces of the drawn sidebars, and for the tab of a layer without a
    /// home and its tab overlays, because they are in no card; the frame factor multiplied by the card factor of the card that holds
    /// the tab, the covered tab for a tab overlay, whose home card holds the tab of a layer with a home; and None for a surface that
    /// the shown space does not hold.
    pub fn surface_text_size(
        &self,
        surface: &str,
        sections: &[String],
    ) -> Result<Option<f64>, String> {
        if sections.iter().any(|section| section == surface) {
            return self.frame_factor().map(Some);
        }
        let Some(space) = self.opened().and_then(|project| project.active_space()) else {
            return Ok(None);
        };
        self.space_text_size(space, self.covered_tab(surface))
    }

    /// stored_text_size returns the text scale of the view of surface in a space of the window that is off the screen, which a view
    /// reads before it has read a scale: the frame factor multiplied by the factor of its stored card, the frame factor for a stored
    /// layer without a home and its overlays, and None for a surface that no such space holds
    /// ([rendering](../../../docs/spec/text-size.md#rendering)).
    pub fn stored_text_size(&self, surface: &str) -> Result<Option<f64>, String> {
        let tab = self.covered_tab(surface);
        let shown = self.shown_project_and_space();
        for project in self.open.iter().filter_map(|id| self.project(id)) {
            for space in project.record["spaces"].as_array().into_iter().flatten() {
                // The shown space is read by surface_text_size.
                if shown
                    .as_ref()
                    .is_some_and(|(id, at)| *id == project.id && space["id"] == at.as_str())
                {
                    continue;
                }
                if let Some(scale) = self.space_text_size(space, tab)? {
                    return Ok(Some(scale));
                }
            }
        }
        Ok(None)
    }

    /// covered_tab returns the tab whose text scale the view of surface reads: the covered tab for a tab overlay, and the tab
    /// surface itself otherwise ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    fn covered_tab<'a>(&self, surface: &'a str) -> &'a str {
        self.overlay_parts(surface).map_or(surface, |(tab, _)| tab)
    }

    /// space_text_size returns the text scale of the tab tab in the stored space space: the frame factor for the tab of a layer
    /// without a home, the frame factor multiplied by the card factor of the card that holds the tab, and None for a tab that the
    /// space does not hold.
    fn space_text_size(&self, space: &Value, tab: &str) -> Result<Option<f64>, String> {
        let layout = &space["layout"];
        if layout["layers"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|layer| layer["id"] == tab)
        {
            return self.frame_factor().map(Some);
        }
        let card = cards_of(&layout["state"]["root"]).into_iter().find(|card| {
            card["data"]["tabs"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|held| held["id"] == tab)
        });
        match card {
            Some(card) => Ok(Some(self.frame_factor()? * card_text_size(&card["data"]))),
            None => Ok(None),
        }
    }

    /// frame_factor returns the frame factor, the applied common setting `textSize`.
    fn frame_factor(&self) -> Result<f64, String> {
        let (value, _) = self.applied("textSize");
        value
            .as_f64()
            .ok_or_else(|| format!("the applied setting textSize is {value}, not a number"))
    }

    /// shown_space returns the project and the space that the window shows, or None while the project home is in front.
    fn shown_space(&self) -> Option<(String, String)> {
        if self.screen() == Screen::Home {
            return None;
        }
        let project = self.opened()?;
        let space = project.active_space()?["id"].as_str()?.to_string();
        Some((project.id.clone(), space))
    }

    /// content_factors returns each content card of the shown space with its card factor in the order of the tree, none while the
    /// window shows no space.
    fn content_factors(&self) -> Result<Vec<(String, f64)>, String> {
        let Some(space) = self
            .shown_space()
            .and_then(|_| self.opened())
            .and_then(|project| project.active_space())
        else {
            return Ok(Vec::new());
        };
        let root = read_state(&space["layout"]["state"])?;
        Ok(root
            .cards()
            .into_iter()
            .filter(|card| !is_place(&card.id))
            .map(|card| {
                (
                    card.id.clone(),
                    card.data.as_ref().map_or(1.0, card_text_size),
                )
            })
            .collect())
    }

    /// pressed_card returns the pressed card while the window shows its space and its layout holds it.
    fn pressed_card(&self) -> Option<String> {
        let Some(Pressed::Card {
            project,
            space,
            card,
        }) = &self.pressed
        else {
            return None;
        };
        let shown = self.shown_space()? == (project.clone(), space.clone());
        let held = self
            .content_factors()
            // silent: content factors that could not be read hold no size, and their error is shown when the text size is read.
            .ok()?
            .iter()
            .any(|(id, _)| id == card);
        (shown && held).then(|| card.clone())
    }

    /// focused_content_card returns the focused card of the shown space when it is a content card of its layout.
    fn focused_content_card(&self) -> Option<String> {
        let focused = self.opened()?.active_space()?["layout"]["focusedId"]
            .as_str()?
            .to_string();
        let held = self
            .content_factors()
            // silent: content factors that could not be read hold no size, and their error is shown when the text size is read.
            .ok()?
            .iter()
            .any(|(id, _)| *id == focused);
        held.then_some(focused)
    }
}

/// step returns the factor that command gives the factor current: the next larger text size step, the next smaller one, or 1.
/// Enlarging at the largest step and reducing at the smallest leave the factor.
fn step(command: &str, current: f64) -> Result<f64, String> {
    // The steps differ by at least a hundredth, so a millionth tells a step from the stored factor.
    const SAME: f64 = 1e-6;
    let steps: Vec<f64> = declarations()
        .setting_choices("textSize")
        .ok_or_else(|| "workbench.json: settings.textSteps is no list".to_string())?
        .iter()
        .map(|value| {
            value
                .as_f64()
                .ok_or_else(|| format!("workbench.json: the text size step {value} is no number"))
        })
        .collect::<Result<_, _>>()?;
    Ok(match command {
        "core.text.larger" => steps
            .iter()
            .copied()
            .find(|value| *value > current + SAME)
            // default: at the largest step the size stays where it is.
            .unwrap_or(current),
        "core.text.smaller" => steps
            .iter()
            .copied()
            .rev()
            .find(|value| *value < current - SAME)
            // default: at the smallest step the size stays where it is.
            .unwrap_or(current),
        "core.text.reset" => 1.0,
        _ => return Err(format!("{command} is no text size command")),
    })
}
