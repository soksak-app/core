//! The questions of the modified tabs before a removal of the gpuikit workbench ([tab reports](../../../docs/spec/plugins.md#tab-reports)):
//! an operation that removes a space or a project, or closes the window, asks one modified tab at a time, the tabs of the shown space
//! first. The window keeps the view of every tab of its spaces and project tabs ([placement](crate::placement)), so a tab that it
//! does not show can hold changes, and the window shows its project and its space before the question, which stands at the tab.
//! Close without saving goes on to the next tab, and Do not close and closing the layer end the operation with every tab kept. The shell runs
//! the steps ([Shell::settle_modified](crate::shell::Shell::settle_modified)); the model holds what each step reads and changes.

use gpui_kit::{Pixels, Size};
use serde_json::json;

use crate::{
    binder::Binder,
    card_commands::{Pick, SECTION_ASK, Unsaved, card_data_of},
    commands::ModelCommand,
    layout::{card_data, groups::GroupTree, state::read_state},
    shell::{Model, Screen},
    sidebar_sections::section_rect,
};

/// Settle is what an operation removes or closes, whose modified tabs the window asks about before it proceeds: a space of a
/// project, a project, every project of the window, or a card, whose close asks about the sections of its sides after its tabs.
#[derive(Clone, Debug, PartialEq)]
pub enum Settle {
    Space { project: String, space: String },
    Project(String),
    Window,
    Card(String),
}

/// Unsettled is a modified surface that a settle asks about: its project, its space and its id, a tab id or a section surface id,
/// with the sidebar that shows a section surface, None for a tab.
#[derive(Clone, Debug, PartialEq)]
pub struct Unsettled {
    pub project: String,
    pub space: String,
    pub tab: String,
    pub sidebar: Option<String>,
}

impl Model {
    /// is_modified returns whether the surface of the tab tab holds changes that are not saved.
    pub fn is_modified(&self, tab: &str) -> bool {
        self.modified.contains(tab)
    }

    /// unsettled returns the modified tabs of scope in the order of their questions: the tabs of the shown space first, then the
    /// tabs of the other spaces in the order of the project tabs of the window, of the spaces of each project and of the cards and
    /// the tabs of each layout. A project that the window does not hold as a project tab has no view in the window and so no
    /// modified tab. A space scope of a project that the window does not hold, or of a space that the project does not hold, is
    /// refused, and so is a stored layout that does not read.
    pub fn unsettled(
        &self,
        scope: &Settle,
        plane: Option<Size<Pixels>>,
    ) -> Result<Vec<Unsettled>, String> {
        let projects: Vec<&str> = match scope {
            Settle::Window => self.open.iter().map(String::as_str).collect(),
            // The close of a card asks about its tabs itself, and the settle asks about the sections of its sides.
            Settle::Card(_) => Vec::new(),
            Settle::Project(id) | Settle::Space { project: id, .. } => self
                .open
                .iter()
                .filter(|open| *open == id)
                .map(String::as_str)
                .collect(),
        };
        if let Settle::Space { project, space } = scope {
            let held = self
                .project(project)
                .filter(|_| !projects.is_empty())
                .ok_or_else(|| format!("the window holds no project {project}"))?;
            crate::layout::spaces::space_in(&held.record, space)?;
        }
        let shown = self.opened().map(|project| {
            let space = project
                .active_space()
                .and_then(|space| space["id"].as_str())
                // default: a window without an active space names no space.
                .unwrap_or_default();
            (project.id.as_str(), space)
        });
        let mut found = Vec::new();
        for id in projects {
            let Some(project) = self.project(id) else {
                continue;
            };
            for space in project.record["spaces"].as_array().into_iter().flatten() {
                // default: a card without data holds no tabs.
                // default: a space without a text id matches no space that the scope names.
                let space_id = space["id"].as_str().unwrap_or_default();
                if let Settle::Space { space: only, .. } = scope
                    && only != space_id
                {
                    continue;
                }
                let root = read_state(&space["layout"]["state"])
                    .map_err(|error| format!("project {id} space {space_id}: {error}"))?;
                for card in root.cards() {
                    let tabs = card
                        .data
                        .as_ref()
                        .map(card_data::tabs_of)
                        // default: a card without data holds no tabs.
                        .unwrap_or_default();
                    for tab in tabs {
                        let Some(tab) = tab["id"].as_str().filter(|tab| self.is_modified(tab))
                        else {
                            continue;
                        };
                        found.push(Unsettled {
                            project: id.to_string(),
                            space: space_id.to_string(),
                            tab: tab.to_string(),
                            sidebar: None,
                        });
                    }
                }
            }
        }
        // The sort is stable, so the tabs keep their order within the shown space and within the others.
        found.sort_by_key(|at| shown != Some((at.project.as_str(), at.space.as_str())));
        let first = found
            .iter()
            .take_while(|at| shown == Some((at.project.as_str(), at.space.as_str())))
            .count();
        let sections = self.unsettled_sections(scope, plane)?;
        found.splice(first..first, sections);
        Ok(found)
    }

    /// holds_modified_sections returns whether a side of a content card inside the card id of tree holds a modified section surface
    /// of the shown space.
    pub(crate) fn holds_modified_sections(&self, tree: &GroupTree, id: &str) -> bool {
        let Some(space) = self
            .opened()
            .and_then(|project| project.active_space())
            .and_then(|space| space["id"].as_str())
        else {
            return false;
        };
        let cards = tree.content_inside(id);
        self.modified.iter().any(|surface| {
            surface
                .strip_prefix(space)
                .and_then(|rest| rest.strip_prefix('/'))
                .and_then(|rest| rest.split_once(':'))
                .is_some_and(|(card, _)| cards.iter().any(|inside| inside == card))
        })
    }

    /// unsettled_sections returns the modified section surfaces of the shown space that scope removes or closes, in the order of the
    /// sidebars that the plane draws: every section of the shown space for the window, its project or the space, and the sections
    /// of the sides of the content cards inside the card of a card close. Only the shown space holds section surfaces, whose ids are
    /// `<space id>/<sidebar id>/<section id>` ([sections](../../../docs/spec/plugins.md#sections)).
    fn unsettled_sections(
        &self,
        scope: &Settle,
        plane: Option<Size<Pixels>>,
    ) -> Result<Vec<Unsettled>, String> {
        let Some((project, space)) = self.opened().and_then(|project| {
            project
                .active_space()
                .and_then(|space| space["id"].as_str())
                .map(|space| (project.id.clone(), space.to_string()))
        }) else {
            return Ok(Vec::new());
        };
        let cards: Option<Vec<String>> = match scope {
            Settle::Window => self.open.contains(&project).then(Vec::new),
            Settle::Project(id) => (*id == project).then(Vec::new),
            Settle::Space {
                project: id,
                space: only,
            } => (*id == project && *only == space).then(Vec::new),
            Settle::Card(card) => Some(self.plane_tree(plane)?.content_inside(card)),
        };
        let Some(cards) = cards else {
            return Ok(Vec::new());
        };
        // The order of the sidebars is the order that the plane draws; while the project home stands in front of the space, no plane
        // orders them, and the sections keep the order of their ids.
        let order: Vec<String> = match self.screen() {
            Screen::Work => self
                .space_sidebars(plane)?
                .into_iter()
                .map(|sidebar| sidebar.sidebar)
                .collect(),
            _ => Vec::new(),
        };
        let prefix = format!("{space}/");
        let mut sections: Vec<(String, String)> = self
            .modified
            .iter()
            .filter_map(|surface| {
                let (sidebar, section) = surface.strip_prefix(&prefix)?.split_once('/')?;
                (!section.contains('/')).then(|| (sidebar.to_string(), surface.clone()))
            })
            .filter(|(sidebar, _)| match scope {
                Settle::Card(_) => sidebar
                    .split_once(':')
                    .is_some_and(|(card, _)| cards.iter().any(|inside| inside == card)),
                _ => true,
            })
            .collect();
        sections.sort_by_key(|(sidebar, surface)| {
            (
                order
                    .iter()
                    .position(|drawn| drawn == sidebar)
                    .unwrap_or(usize::MAX),
                surface.clone(),
            )
        });
        Ok(sections
            .into_iter()
            .map(|(sidebar, surface)| Unsettled {
                project: project.clone(),
                space: space.clone(),
                tab: surface,
                sidebar: Some(sidebar),
            })
            .collect())
    }

    /// window_tab returns the stored tab tab of a space of a project tab of the window, or None for a tab that the window does not
    /// hold. A stored layout that does not read holds no tab.
    pub(crate) fn window_tab(&self, tab: &str) -> Option<serde_json::Value> {
        self.open
            .iter()
            .filter_map(|id| self.project(id))
            .flat_map(|project| project.record["spaces"].as_array().into_iter().flatten())
            // silent: a stored layout that does not read holds no tab here; the settle refuses it with its error.
            .filter_map(|space| read_state(&space["layout"]["state"]).ok())
            .flat_map(|root| {
                root.cards()
                    .into_iter()
                    .filter_map(|card| card.data.as_ref().map(card_data::tabs_of))
                    .flatten()
                    .collect::<Vec<_>>()
            })
            .find(|held| held["id"] == tab)
    }

    /// still_unsettled returns whether the tab of at is still modified and still in its space, which an earlier answer or a change
    /// of the layout during the questions can end.
    pub fn still_unsettled(&self, at: &Unsettled, plane: Option<Size<Pixels>>) -> bool {
        let scope = Settle::Space {
            project: at.project.clone(),
            space: at.space.clone(),
        };
        self.unsettled(&scope, plane)
            .is_ok_and(|tabs| tabs.iter().any(|held| held.tab == at.tab))
    }

    /// show_unsettled shows the plane of the space of at in front of the project home and the settings tab, and activates that space
    /// when another space of the project shows. The project of at is the shown project.
    pub fn show_unsettled(&mut self, at: &Unsettled) -> Result<(), String> {
        if self.shown.as_deref() != Some(at.project.as_str()) {
            return Err(format!("project {} is not shown", at.project));
        }
        self.browsing = false;
        self.settings.front = false;
        if !self.unsettled_shown(at) {
            self.run(ModelCommand::SpaceActivate, &json!({"id": at.space}))?;
        }
        Ok(())
    }

    /// unsettled_shown returns whether the window shows the plane of the space of at.
    pub fn unsettled_shown(&self, at: &Unsettled) -> bool {
        let space = self
            .opened()
            .filter(|project| project.id == at.project)
            .and_then(|project| project.active_space())
            .and_then(|space| space["id"].as_str());
        !self.browsing && !self.settings.front && space == Some(at.space.as_str())
    }

    /// ask_settle opens the question then, of a removal or of the apply of a plugin change, of the tab of at at that tab in the
    /// plane that the last frame drew at the size plane, whose discard goes on to the next question, and returns true. A card that presents across the plane hides the other cards, so the
    /// window restores the arrangement and returns false, and the next frame draws the tab. A tab that the last frame of the
    /// arrangement did not draw is refused.
    pub fn ask_settle(
        &mut self,
        at: &Unsettled,
        then: Unsaved,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<bool, String> {
        if at.sidebar.is_some() {
            return self.ask_section(at, then, binder, plane);
        }
        let tree = self.plane_tree(plane)?;
        let (card, tab) = tree
            .cards()
            .into_iter()
            .find_map(|card| {
                card_data::tabs_of(&card_data_of(&tree, &card))
                    .into_iter()
                    .find(|held| held["id"] == at.tab.as_str())
                    .map(|held| (card, held))
            })
            .ok_or_else(|| format!("no tab {} in the shown space", at.tab))?;
        self.settled = None;
        match self.ask_unsaved(&tree, &card, &tab, then, binder) {
            Ok(_) => Ok(true),
            Err(_) if self.fullscreen.is_some() => {
                self.fullscreen = None;
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// ask_section opens the question then of the section surface of at in the sidebar of at, after the window shows it: a card that
    /// presents across the plane is restored, a window sidebar whose switch is off is switched on once, a folded side of a card opens,
    /// and a `tabs` set selects the section; each of those returns false, and a later frame asks at the section that it draws. A
    /// section that the shown space does not hold is refused.
    pub fn ask_section(
        &mut self,
        at: &Unsettled,
        then: Unsaved,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<bool, String> {
        let sidebars = self.space_sidebars(plane)?;
        let held = sidebars
            .iter()
            .find(|sidebar| Some(&sidebar.sidebar) == at.sidebar.as_ref())
            .and_then(|sidebar| {
                sidebar
                    .sections
                    .iter()
                    .find(|section| section.surface_id == at.tab)
                    .map(|section| (sidebar, section))
            });
        // A card that presents across the plane hides the other cards with their sides and the window sidebars.
        let hidden = held.is_none_or(|(sidebar, _)| sidebar.window && !sidebar.drawn);
        if hidden && self.fullscreen.is_some() {
            self.fullscreen = None;
            return Ok(false);
        }
        let (sidebar, section) =
            held.ok_or_else(|| format!("no section {} in the shown space", at.tab))?;
        if hidden {
            // The switch of the side turns on once; the frames that follow its change draw the sidebar.
            if self.settle_toggled.as_deref() != Some(at.tab.as_str()) {
                self.settle_toggled = Some(at.tab.clone());
                self.settle_toggle = Some(sidebar.side.to_string());
            }
            return Ok(false);
        }
        if !sidebar.open {
            let card = sidebar
                .card
                .clone()
                .ok_or_else(|| format!("sidebar {} is folded", sidebar.sidebar))?;
            self.sidebar_command(
                "core.card.sidebar.show",
                &json!({"card": card, "side": sidebar.side, "shown": true}),
                plane,
            )?;
            return Ok(false);
        }
        if sidebar.tabs() && sidebar.tab.as_deref() != Some(section.section.id.as_str()) {
            self.section_command(
                "core.sidebar.section.select",
                &json!({"sidebar": sidebar.sidebar, "section": section.section.id}),
                plane,
            )?;
            return Ok(false);
        }
        // The question stands at the section that the last frame drew.
        let Some(rect) = section_rect(binder, &at.tab) else {
            return Ok(false);
        };
        let (name, plugin, card) = (
            section.section.name.clone(),
            section.plugin.clone(),
            sidebar.card.clone(),
        );
        self.settled = None;
        self.ask_surface(
            format!("{name} {SECTION_ASK}"),
            &plugin,
            // default: a window sidebar stands in no card, and the layer of its question names none.
            card.unwrap_or_default(),
            rect,
            at.tab.clone(),
            then,
        );
        Ok(true)
    }

    /// settle_answer returns the answer to the question then of the tab tab: None while the question is open, true after its
    /// discard, Close without saving or Apply without saving, and false after its keep, Do not close or Do not apply, or a close of
    /// the layer.
    pub fn settle_answer(&mut self, tab: &str, then: &Unsaved) -> Option<bool> {
        let open = self.picker.as_ref().is_some_and(|picker| {
            picker.pick
                == Pick::Unsaved {
                    tab: tab.to_string(),
                    then: then.clone(),
                }
        });
        // The save of the tab answers the question when its command answers.
        if open || self.saving.as_deref() == Some(tab) {
            return None;
        }
        Some(self.settled.take().as_deref() == Some(tab))
    }

    /// end_settle closes the question of a removal or of the apply of a plugin change that is open.
    pub fn end_settle(&mut self) {
        let asking = self.picker.as_ref().is_some_and(|picker| {
            matches!(
                &picker.pick,
                Pick::Unsaved {
                    then: Unsaved::Settle | Unsaved::Apply,
                    ..
                }
            )
        });
        if asking {
            self.picker = None;
        }
        self.settled = None;
        self.settle_toggle = None;
        self.settle_toggled = None;
    }
}
