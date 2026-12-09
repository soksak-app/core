//! The tab overlays of the tabs of the shown space and the command `core.tab.overlay`, which shows an overlay over its tab or hides
//! it: the tab stores its shown overlay as its member `overlay`, and the active tab of its card and the focused card stay
//! ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).

use serde_json::{Value, json};

use crate::{
    layout::{card_data, tree::is_place},
    placement::{declared_overlay, overlay_id},
    plugins::LoadedPlugin,
    shell::Model,
};

/// The command that shows or hides a tab overlay.
const COMMAND: &str = "core.tab.overlay";

/// TabOverlayState is an overlay of a tab: its name `<plugin id>.<overlay id>`, the label of its toggle and whether the tab shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabOverlayState {
    pub overlay: String,
    pub label: String,
    pub shown: bool,
}

impl TabOverlayState {
    /// value returns the overlay as `core.grid` reports it, `{overlay, label, shown}`.
    pub fn value(&self) -> Value {
        json!({"overlay": self.overlay, "label": self.label, "shown": self.shown})
    }
}

impl Model {
    /// tab_overlays returns the names of the overlays of the stored tab tab, in the order of the plugin ids and, for one plugin, in
    /// the order of its list: each overlay of a loaded plugin that matches the tab, that the tab stores in its member `overlays` or
    /// `overlay`, or that a show opened on the tab. An overlay matches a tab whose plugin is loaded and lists the category of the
    /// overlay; an overlay that lists `apps` matches only a tab whose program state has an `app` among them.
    pub fn tab_overlays(&self, tab: &Value) -> Vec<String> {
        let id = tab["id"].as_str();
        let stored = tab["overlay"].as_str();
        let matched: Vec<&str> = tab["overlays"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let open = id.and_then(|id| self.overlays_open.get(id));
        let app = id
            .and_then(|id| self.program(id))
            .and_then(|program| program.app.as_ref());
        let owner = self
            .plugins
            .iter()
            .find(|plugin| Some(plugin.id.as_str()) == tab["plugin"].as_str());
        let mut plugins: Vec<&LoadedPlugin> = self.plugins.iter().collect();
        plugins.sort_by(|one, other| one.id.cmp(&other.id));
        let mut names = Vec::new();
        for plugin in plugins {
            for overlay in &plugin.overlays {
                let name = overlay.name(&plugin.id);
                let matches = owner.is_some_and(|owner| {
                    owner.categories.contains(&overlay.category)
                        && overlay
                            .apps
                            .as_ref()
                            .is_none_or(|apps| app.is_some_and(|app| apps.contains(app)))
                });
                if matches
                    || matched.contains(&name.as_str())
                    || stored == Some(name.as_str())
                    || open.is_some_and(|open| open.contains(&name))
                {
                    names.push(name);
                }
            }
        }
        names
    }

    /// tab_overlay_states returns the overlays of the stored tab tab as `core.grid` reports them and the head of its card draws them,
    /// `{overlay, label, shown}` in the order of `tab_overlays`, where shown tells whether the tab stores the overlay as its member
    /// `overlay`.
    pub fn tab_overlay_states(&self, tab: &Value) -> Vec<TabOverlayState> {
        self.tab_overlays(tab)
            .into_iter()
            .filter_map(|name| {
                // silent: tab_overlays returns only the names of the overlays of the loaded plugins, so each name has its label.
                let label = self.plugins.iter().find_map(|plugin| {
                    plugin
                        .overlays
                        .iter()
                        .find(|overlay| overlay.name(&plugin.id) == name)
                        .map(|overlay| overlay.label.clone())
                })?;
                Some(TabOverlayState {
                    shown: tab["overlay"] == name.as_str(),
                    overlay: name,
                    label,
                })
            })
            .collect()
    }

    /// seat_of returns the surface that the seat of the stored tab tab shows: the surface `overlay/<tab id>/<overlay>` of the overlay
    /// that the tab stores as its member `overlay` when a loaded plugin declares it, and the tab itself otherwise, also for a stored
    /// overlay that no loaded plugin declares ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    pub fn seat_of(&self, tab: &Value) -> String {
        // default: the stored tab check does not require a text id, so a tab without one is keyed by the empty id.
        let id = tab["id"].as_str().unwrap_or_default();
        match tab["overlay"].as_str() {
            Some(name) if declared_overlay(self, name).is_some() => overlay_id(id, name),
            _ => id.to_string(),
        }
    }

    /// overlay_state answers the view call command, `overlay.state.read` or `overlay.state.write`, of the view of surface with
    /// params from the open tab state store, in the entry of the surface id ([overlay state](../../../docs/spec/plugins.md#overlay-state)).
    /// A read answers the stored value, null without one, and refuses a stored state of another format; a write stores params as
    /// `{format, value}` with the declared format and answers null, and refuses a value whose JSON text is larger than `maxBytes`,
    /// which keeps the stored state. Both are refused to a surface that is not a tab overlay and to an overlay without `state`.
    pub fn overlay_state(
        &mut self,
        surface: &str,
        command: &str,
        params: &Value,
    ) -> Result<Value, String> {
        let Some((_, name)) = self.overlay_parts(surface) else {
            return Err(format!(
                "view call {command} is served to a tab overlay only"
            ));
        };
        let declared = declared_overlay(self, name)
            .and_then(|(_, overlay)| overlay.state)
            .ok_or_else(|| format!("view call {command}: the overlay state is not declared"))?;
        if command == "overlay.state.write" {
            let bytes = params.to_string().len() as u64;
            if bytes > declared.max_bytes {
                return Err(format!(
                    "tab overlay {surface} state of {bytes} bytes exceeds {}",
                    declared.max_bytes
                ));
            }
            self.tab_states
                .set_state(surface, declared.format, params.clone())?;
            return Ok(Value::Null);
        }
        let Some(state) = self.tab_states.state(surface)? else {
            return Ok(Value::Null);
        };
        match state["format"].as_u64() {
            Some(format) if format == declared.format => Ok(state["value"].clone()),
            _ => Err(format!(
                "tab overlay {surface} state format {} is not {}",
                state["format"], declared.format
            )),
        }
    }

    /// head_overlays returns the overlays whose toggles the head of a card with the card data data draws: the id of its shown tab and
    /// the overlays of that tab, or None while the card shows no tab of a loaded plugin
    /// ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    pub fn head_overlays(&self, data: &Value) -> Option<(String, Vec<TabOverlayState>)> {
        let tab = card_data::active_tab(data)?;
        let id = tab["id"].as_str()?.to_string();
        self.plugins
            .iter()
            .any(|plugin| tab["plugin"] == plugin.id.as_str())
            .then(|| (id, self.tab_overlay_states(&tab)))
    }

    /// tab_overlay runs `core.tab.overlay {tab, overlay, shown}`: it shows the overlay overlay over the tab tab of the shown space when
    /// shown is true and hides it when shown is false, and answers `{tab, overlay, shown, surface}` with the tab id and the surface
    /// id `overlay/<tab id>/<overlay>`, the same when it changes nothing. A show opens the overlay on the tab and stores it as the
    /// member `overlay` of the tab, so showing another overlay hides the first; a hide removes the member when it names the overlay.
    /// An overlay that is not an overlay of the tab is refused and changes nothing.
    pub fn tab_overlay(&mut self, params: &Value) -> Result<Value, String> {
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{COMMAND}: the parameter {key} is no text"))
        };
        let (named, overlay) = (text("tab")?, text("overlay")?);
        let shown = params["shown"].as_bool().ok_or("shown must be a boolean")?;
        let project = self
            .opened()
            .ok_or_else(|| format!("{COMMAND}: the window shows no project"))?;
        let tab = layout_tab(&project.record, &named, &self.window)?;
        let id = tab["id"]
            .as_str()
            .ok_or_else(|| format!("tab {named}: the stored tab has no id"))?
            .to_string();
        if !self.tab_overlays(tab).contains(&overlay) {
            return Err(format!("tab overlay {overlay} does not match tab {id}"));
        }
        let answer = json!({
            "tab": id,
            "overlay": overlay,
            "shown": shown,
            "surface": overlay_id(&id, &overlay),
        });
        if shown {
            let open = self.overlays_open.entry(id.clone()).or_default();
            if !open.contains(&overlay) {
                open.push(overlay.clone());
            }
        }
        let shown_project = self.shown.clone();
        let record = &mut self
            .projects
            .iter_mut()
            .find(|project| Some(&project.id) == shown_project.as_ref())
            .ok_or_else(|| format!("{COMMAND}: the window shows no project"))?
            .record;
        let tab = active_tabs_mut(record)
            .into_iter()
            .find(|tab| tab["id"] == id.as_str())
            .and_then(Value::as_object_mut)
            .ok_or_else(|| format!("tab {id} is no object of the shown space"))?;
        let stored = tab.get("overlay").and_then(Value::as_str);
        if shown && stored != Some(overlay.as_str()) {
            tab.insert("overlay".into(), json!(overlay));
        } else if !shown && stored == Some(overlay.as_str()) {
            tab.remove("overlay");
        }
        Ok(answer)
    }
}

/// layout_tab returns the stored tab that named names in the active space of the project record of the window named window: the
/// tab with that id, or for `current` the active tab of the focused card. A tab of another space fails with that space, a tab of
/// no space fails as not in the layout of the window, and `current` without a focused card or an active tab fails with the window,
/// as `core.layout.select` fails ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
fn layout_tab<'a>(record: &'a Value, named: &str, window: &str) -> Result<&'a Value, String> {
    let active = active_space(record)?;
    let cards = cards_of(&active["layout"]["state"]["root"]);
    let tabs = |card: &'a Value| card["data"]["tabs"].as_array().into_iter().flatten();
    if named == "current" {
        let no_card = || format!("card current names no card: window {window} has no focused card");
        let focused = active["layout"]["focusedId"]
            .as_str()
            .filter(|focused| !is_place(focused))
            .ok_or_else(no_card)?;
        let card = cards
            .iter()
            .find(|card| card["card"] == focused)
            .ok_or_else(no_card)?;
        return tabs(card)
            .find(|tab| tab["id"] == card["data"]["activeId"])
            .ok_or_else(|| {
                format!(
                    "tab current names no tab: card {focused} of window {window} has no active tab"
                )
            });
    }
    if let Some(tab) = cards
        .into_iter()
        .flat_map(tabs)
        .find(|tab| tab["id"] == named)
    {
        return Ok(tab);
    }
    // The tab of a layer without a home is a tab of the active space that no card holds
    // ([layers](../../../docs/spec/plugins.md#layers)).
    if let Some(tab) = active["layout"]["layers"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|tab| tab["id"] == named)
    {
        return Ok(tab);
    }
    let elsewhere = record["spaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|space| space["id"] != active["id"])
        .find(|space| {
            cards_of(&space["layout"]["state"]["root"])
                .into_iter()
                .flat_map(tabs)
                .any(|tab| tab["id"] == named)
        })
        .map(|space| &space["id"]);
    Err(match elsewhere {
        Some(Value::String(space)) => {
            format!("tab {named} is in space {space}, which is not active")
        }
        Some(space) => format!("tab {named} is in a space whose id is {space}, not a text"),
        None => format!("tab {named} is not in the layout of window {window}"),
    })
}

/// active_space returns the active space of the project record.
fn active_space(record: &Value) -> Result<&Value, String> {
    let active = &record["activeSpaceId"];
    record["spaces"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|space| space["id"] == *active)
        .ok_or_else(|| format!("the shown project has no active space {active}"))
}

/// cards_of returns the card nodes that hold card data under node, in workbench order.
pub(crate) fn cards_of(node: &Value) -> Vec<&Value> {
    if node.get("data").is_some() {
        return vec![node];
    }
    if let Some(inner) = node.get("inner") {
        return cards_of(inner);
    }
    node["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|kid| cards_of(&kid["node"]))
        .collect()
}

/// active_tabs returns the stored tabs of the active space of the project record, the tabs of its cards and then the tabs of its layers
/// without a home ([layers](../../../docs/spec/plugins.md#layers)), none for a record without one.
pub(crate) fn active_tabs(record: &Value) -> Vec<&Value> {
    // default: a record without its active space shows no tab.
    let Ok(space) = active_space(record) else {
        return Vec::new();
    };
    cards_of(&space["layout"]["state"]["root"])
        .into_iter()
        .flat_map(|card| card["data"]["tabs"].as_array().into_iter().flatten())
        .chain(space["layout"]["layers"].as_array().into_iter().flatten())
        .collect()
}

/// active_tabs_mut returns the stored tabs of the active space of the project record, the tabs of its cards and the tabs of its layers
/// without a home ([layers](../../../docs/spec/plugins.md#layers)).
pub(crate) fn active_tabs_mut(record: &mut Value) -> Vec<&mut Value> {
    let active = record["activeSpaceId"].clone();
    let Some(layout) = record["spaces"]
        .as_array_mut()
        .and_then(|spaces| spaces.iter_mut().find(|space| space["id"] == active))
        .and_then(|space| space.get_mut("layout"))
        .and_then(Value::as_object_mut)
    else {
        return Vec::new();
    };
    let mut tabs = Vec::new();
    // The members state and layers of the layout are borrowed apart, so the tabs of both are changed in one pass.
    for (member, value) in layout.iter_mut() {
        match member.as_str() {
            "state" => {
                if let Some(root) = value.get_mut("root") {
                    tabs.extend(cards_mut(root).into_iter().flat_map(|card| {
                        card["data"]["tabs"]
                            .as_array_mut()
                            .into_iter()
                            .flat_map(|tabs| tabs.iter_mut())
                    }));
                }
            }
            "layers" => tabs.extend(value.as_array_mut().into_iter().flatten()),
            _ => {}
        }
    }
    tabs
}

/// cards_mut returns the card nodes that hold card data under node.
fn cards_mut(node: &mut Value) -> Vec<&mut Value> {
    if node.get("data").is_some() {
        return vec![node];
    }
    if node.get("inner").is_some() {
        return cards_mut(&mut node["inner"]);
    }
    match node.get_mut("kids").and_then(Value::as_array_mut) {
        Some(kids) => kids
            .iter_mut()
            .flat_map(|kid| cards_mut(&mut kid["node"]))
            .collect(),
        None => Vec::new(),
    }
}
