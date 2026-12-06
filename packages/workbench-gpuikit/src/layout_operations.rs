//! The layout operations of a window on its shown space ([acting on a layout](../../../docs/spec/cli.md#acting-on-a-layout)):
//! `core.layout.select` makes a tab active and focuses its card, and `core.layout.close` closes a tab as the close control of the tab
//! does. `current` names the focused card, or the active tab of the focused card, at each application, and a card or a tab outside
//! the shown space fails with the space that holds it. Each operation decides and changes the layout in one update of the window,
//! so the window applies them one at a time.

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{
    card_commands::{card_data_of, card_node_mut},
    layout::{card_data, groups::GroupTree, tree::is_place},
    shell::Model,
};

/// LAYOUT_COMMANDS are the commands that [Model::layout_command] runs.
pub const LAYOUT_COMMANDS: [&str; 2] = ["core.layout.select", "core.layout.close"];

/// CURRENT names the focused card, or the active tab of the focused card, in a layout operation.
const CURRENT: &str = "current";

impl Model {
    /// layout_command runs the command command of [LAYOUT_COMMANDS] with params on the shown space, whose plane the last frame drew
    /// at the size plane, and returns its answer. A window that shows no project refuses it with `no project is shown`.
    pub fn layout_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let tab = params["tab"]
            .as_str()
            .ok_or_else(|| format!("{command}: the parameter tab is no text"))?;
        let tree = self.plane_tree(plane)?;
        match command {
            "core.layout.select" => {
                let (card, tab) = self.layout_tab(&tree, tab)?;
                self.show_layout_tab(&tree, &card, &tab)?;
                Ok(json!({"card": card, "tab": tab}))
            }
            // No tab of the window takes the id of a tab that the window closed, so a closed tab is in no layout.
            "core.layout.close" if self.closed_tabs.contains(tab) => Ok(json!({"closed": true})),
            "core.layout.close" => {
                let (_, tab) = self.layout_tab(&tree, tab)?;
                self.close_tab(&tab, plane)
            }
            _ => Err(format!("{command} is no layout operation")),
        }
    }

    /// layout_card resolves the card of a layout operation on tree: `current` is the focused card, and a card that is no card of the
    /// plane, or a window sidebar, fails with the place where it is.
    pub(crate) fn layout_card(&self, tree: &GroupTree, id: &str) -> Result<String, String> {
        if id == CURRENT {
            return self
                .opened()
                .and_then(|project| project.active_space())
                .and_then(|space| space["layout"]["focusedId"].as_str())
                .filter(|focused| tree.holds(focused) && !is_place(focused))
                .map(str::to_string)
                .ok_or_else(|| {
                    format!(
                        "card current names no card: window {} has no focused card",
                        self.window
                    )
                });
        }
        if tree.holds(id) && !is_place(id) {
            return Ok(id.to_string());
        }
        Err(self.out_of_layout(id))
    }

    /// layout_tab resolves the tab of a layout operation on tree to its card and itself: `current` is the active tab of the focused
    /// card, and a tab that no card of the plane holds fails with the place where it is.
    pub(crate) fn layout_tab(
        &self,
        tree: &GroupTree,
        id: &str,
    ) -> Result<(String, String), String> {
        if id == CURRENT {
            let card = self.layout_card(tree, id)?;
            let active = card_data::active_tab(&card_data_of(tree, &card))
                .and_then(|tab| tab["id"].as_str().map(str::to_string))
                .ok_or_else(|| {
                    format!(
                        "tab current names no tab: card {card} of window {} has no active tab",
                        self.window
                    )
                })?;
            return Ok((card, active));
        }
        if let Some(card) = tree
            .cards()
            .into_iter()
            .find(|card| holds_tab(&card_data_of(tree, card), id))
        {
            return Ok((card, id.to_string()));
        }
        Err(self.outside("tab", id, &|root| node_holds_tab(root, id)))
    }

    /// show_layout_tab makes tab the active tab of the card card of tree and focuses the card, and leaves a tab that is already active
    /// in the focused card of a shown arrangement as it is. A card that a fullscreen card hides restores the arrangement
    /// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
    pub(crate) fn show_layout_tab(
        &mut self,
        tree: &GroupTree,
        card: &str,
        tab: &str,
    ) -> Result<(), String> {
        let hidden = self.shown_fullscreen(tree).is_some_and(|shown| {
            !tree
                .content_inside(&shown)
                .iter()
                .any(|inside| inside == card)
        });
        let layout = self.shown_layout_mut()?;
        let focused = layout["focusedId"] == card;
        let node = card_node_mut(&mut layout["state"]["root"], card)
            .ok_or_else(|| format!("card {card} is not in the stored layout"))?;
        if node["data"]["activeId"] == tab && focused && !hidden {
            return Ok(());
        }
        node["data"]["activeId"] = json!(tab);
        layout["focusedId"] = json!(card);
        if hidden {
            self.picker = None;
            self.fullscreen = None;
        }
        Ok(())
    }
}

/// holds_tab returns whether the card data data holds the tab id.
fn holds_tab(data: &Value, id: &str) -> bool {
    card_data::tabs_of(data).iter().any(|tab| tab["id"] == id)
}

/// node_holds_tab returns whether a card under the stored node holds the tab id.
fn node_holds_tab(node: &Value, id: &str) -> bool {
    holds_tab(&node["data"], id)
        || node
            .get("inner")
            .is_some_and(|inner| node_holds_tab(inner, id))
        || node["kids"]
            .as_array()
            .is_some_and(|kids| kids.iter().any(|kid| node_holds_tab(&kid["node"], id)))
}
