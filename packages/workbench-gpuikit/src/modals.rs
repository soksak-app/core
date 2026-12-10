//! The modals of a window ([presentations](../../../docs/spec/plugins.md#presentations)): `core.layout.open` with the presentation
//! `modal` adds a modal of a plugin that declares it, `core.modal.place` turns a modal into a tab at its place or at a card and side,
//! `core.modal.close` ends a modal, and `core.modals` and `core.modal` report them. The modals wait in the order of their opens and the
//! first is shown while the window shows no dialog ([dialogs](crate::dialogs)); the gpuikit workbench opens no native modal that would
//! hide it. A modal is a dialog surface whose view draws its frame: the placement places the view of the shown modal in the seat of a
//! dialog ([Model::shown_dialog]), the title that the view reports with `tab.title` is the title of the modal, and the close of its
//! view ends it.

use gpui_kit::{Pixels, Size};
use serde_json::{Value, json};

use crate::{card_commands::same_json, layout::tree::is_place, shell::Model};

/// MODAL_COMMANDS are the commands that [Model::modal_command] runs.
pub const MODAL_COMMANDS: [&str; 3] =
    ["core.modal.place", "core.modal.close", "core.modal.dismiss"];

/// MODAL_NAME is the dialog name of a modal in its surface id and its start value `dialog`.
pub(crate) const MODAL_NAME: &str = "@modal";

/// SIDES are the sides toward which a modal places its tab.
const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// Modal is a modal of the window: its surface id, its plugin, its params, the place where Open as tab puts it, `{card, side,
/// neighbour}`, and its opener, the surface of the caller of the open or `core`.
#[derive(Clone, Debug, PartialEq)]
pub struct Modal {
    pub tab: String,
    pub plugin: String,
    pub params: Value,
    pub place: Value,
    pub opener: String,
}

impl Model {
    /// modal_command runs the command command of [MODAL_COMMANDS] with params on the plane of the size plane and returns its answer.
    pub fn modal_command(
        &mut self,
        command: &str,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        match command {
            "core.modal.place" => self.place_modal(params, plane),
            "core.modal.close" => {
                let tab = modal_tab(command, params)?;
                if self.ended_modals.contains(tab) {
                    return Ok(json!({"closed": true}));
                }
                let at = self.modal_at(tab)?;
                self.end_modal(at, None);
                Ok(json!({"closed": true}))
            }
            // Escape in the native menu runs this command; the picker is the only native menu of the gpuikit workbench.
            "core.modal.dismiss" => {
                self.picker = None;
                Ok(Value::Null)
            }
            _ => Err(format!("{command} is no modal command")),
        }
    }

    /// open_modal adds a modal of plugin with the checked params whose place is the card card, side and neighbour and whose opener is
    /// opener, the surface of the caller of the open or `core`, and answers
    /// `{card: null, tab}` with its surface id. A modal of the plugin with params equal as JSON values that is shown or waits is the
    /// answer again. A plugin that does not declare the presentation modal is refused.
    pub(crate) fn open_modal(
        &mut self,
        plugin: &str,
        params: Option<&Value>,
        place: Value,
        opener: &str,
    ) -> Result<Value, String> {
        let loaded = self.surface_plugin(plugin)?;
        if !loaded
            .presentations
            .iter()
            .any(|presentation| presentation == "modal")
        {
            return Err(format!(
                "plugin {plugin} does not declare the presentation modal"
            ));
        }
        // A modal is a dialog surface, and a dialog stays a view until the top layer draws spec dialogs
        // ([declaration](../../../docs/spec/plugin-ui.md#declaration)).
        if loaded
            .composition
            .as_ref()
            .is_some_and(|composition| crate::spec_host::spec_ui_of(composition).is_some())
        {
            return Err(format!(
                "plugin {plugin} draws its surface from a spec, and a modal is a view"
            ));
        }
        // default: a modal opened without params has the params null, as a tab stored without params.
        let wanted = loaded.tab_params(params)?.unwrap_or(Value::Null);
        if let Some(same) = self
            .modals
            .iter()
            .find(|modal| modal.plugin == plugin && same_json(&modal.params, &wanted))
        {
            return Ok(json!({"card": null, "tab": same.tab}));
        }
        self.modal_count += 1;
        let tab = format!(
            "dialog/{}/{plugin}/{MODAL_NAME}-{}",
            self.window, self.modal_count
        );
        self.modals.push(Modal {
            tab: tab.clone(),
            plugin: plugin.to_string(),
            params: wanted,
            place,
            opener: opener.to_string(),
        });
        Ok(json!({"card": null, "tab": tab}))
    }

    /// modals_status returns the value of `core.modals`: the modals of the window, the shown one first and then the waiting ones in
    /// their order, each with the title that its view reported, null while it reported none.
    pub fn modals_status(&self) -> Value {
        Value::Array(
            self.modals
                .iter()
                .enumerate()
                .map(|(at, modal)| {
                    json!({
                        "tab": modal.tab, "plugin": modal.plugin, "params": modal.params, "title": self.labels.get(&modal.tab),
                        "place": modal.place, "opener": modal.opener, "shown": at == 0 && self.dialog.is_none(),
                    })
                })
                .collect(),
        )
    }

    /// modal_status returns the value of `core.modal`: the open dialog or the shown modal as a dialog surface of the mode `dialog`
    /// with its plugin, or null ([dialogs](../../../docs/spec/plugins.md#dialogs)).
    pub fn modal_status(&self) -> Value {
        if let Some(dialog) = &self.dialog {
            return json!({"id": dialog.surface, "mode": "dialog", "document": null, "plugin": dialog.plugin});
        }
        self.modals.first().map_or(Value::Null, |modal| {
            json!({"id": modal.tab, "mode": "dialog", "document": null, "plugin": modal.plugin})
        })
    }

    /// place_modal runs `core.modal.place {tab, card?, side?}`: the modal becomes a new tab of its plugin with its params at its place
    /// without card, else in card, or with a side in the neighbour of the card toward the side, which a split of the card makes when
    /// there is none; then the modal ends. The answer is `{card, tab}` with the new tab, selected and its card focused. A refusal of the
    /// layout leaves the modal.
    fn place_modal(
        &mut self,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let at = self.modal_at(modal_tab("core.modal.place", params)?)?;
        let modal = self.modals[at].clone();
        let side = params.get("side").and_then(Value::as_str);
        if let Some(side) = side.filter(|side| !SIDES.contains(side)) {
            return Err(crate::layout::cuts::unknown_side(side));
        }
        let (card, side) = match params.get("card") {
            // default: a place without card is the place of the modal with its side.
            None => (
                // default: the modal place holds a card text whenever this arm reads it.
                modal.place["card"].as_str().unwrap_or_default().to_string(),
                modal.place["side"].as_str().map(str::to_string),
            ),
            Some(card) => (
                card.as_str()
                    .ok_or_else(|| "core.modal.place: the parameter card is no text".to_string())?
                    .to_string(),
                side.map(str::to_string),
            ),
        };
        let tree = self.plane_tree(plane)?;
        let card = self.layout_card(&tree, &card)?;
        self.changeable(&tree, &card)?;
        let params = (!modal.params.is_null()).then_some(&modal.params);
        let beside = side.as_deref().and_then(|side| {
            tree.neighbour(&card, side)
                .filter(|other| !is_place(other) && !tree.is_group(other))
        });
        let made = match (side.as_deref(), beside) {
            (_, Some(target)) => {
                let added = self.add_tab(&target, &modal.plugin, params, plane)?;
                json!({"card": target, "tab": added["tab"]})
            }
            (Some(side), None) => self.split_card(&card, side, &modal.plugin, params, plane)?,
            (None, None) => {
                let added = self.add_tab(&card, &modal.plugin, params, plane)?;
                // A group card adds a content card inside it, which the add focused.
                let holder = self
                    .opened()
                    .and_then(|project| project.active_space())
                    .map(|space| space["layout"]["focusedId"].clone())
                    // default: a window without an active space has no focused card.
                    .unwrap_or(Value::Null);
                json!({"card": holder, "tab": added["tab"]})
            }
        };
        // The new tab starts with the tab state that the view of the modal wrote last
        // ([presentations](../../../docs/spec/plugins.md#presentations)).
        // silent: a store that is not open holds no state of the modal.
        let state = self.tab_states.state(&modal.tab).ok().flatten().cloned();
        if let (Some(state), Some(tab)) = (state, made["tab"].as_str())
            && let Some(format) = state["format"].as_u64()
        {
            self.tab_states
                .set_state(tab, format, state["value"].clone())?;
        }
        // The new tab starts with the tab state of the modal, so it takes the tab files of the modal too
        // ([data files](../../../docs/spec/native-surfaces.md#data-files)).
        self.end_modal(at, made["tab"].as_str());
        Ok(made)
    }

    /// modal_at returns the position of the modal tab among the modals of the window, or refuses a tab that is no modal of it.
    fn modal_at(&self, tab: &str) -> Result<usize, String> {
        self.modals
            .iter()
            .position(|modal| modal.tab == tab)
            .ok_or_else(|| format!("tab {tab} is no modal of window {}", self.window))
    }

    /// end_modal ends the modal at the position at, which a close answers again, forgets the title of its view, removes the entry of
    /// its tab state and shows the next waiting modal. Its tab files end with its tab state, or move to the tab files_to that
    /// `core.modal.place` made of it ([data files](../../../docs/spec/native-surfaces.md#data-files)).
    fn end_modal(&mut self, at: usize, files_to: Option<&str>) {
        let modal = self.modals.remove(at);
        self.labels.remove(&modal.tab);
        self.tab_states.remove(&modal.tab);
        self.end_tab_files(&modal.tab, files_to);
        self.ended_modals.insert(modal.tab);
    }

    /// end_shown_modal ends the shown modal when its surface is surface, the close or the stop of its view, and returns whether it
    /// ended: a modal shows while the window shows no dialog.
    pub(crate) fn end_shown_modal(&mut self, surface: &str) -> bool {
        let shown = self.dialog.is_none()
            && self
                .modals
                .first()
                .is_some_and(|modal| modal.tab == surface);
        if shown {
            self.end_modal(0, None);
        }
        shown
    }
}

/// modal_tab returns the parameter tab of the modal command command.
fn modal_tab<'a>(command: &str, params: &'a Value) -> Result<&'a str, String> {
    params["tab"]
        .as_str()
        .ok_or_else(|| format!("{command}: the parameter tab is no text"))
}
