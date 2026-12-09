//! The commands of the card head of a window ([card tools](../../../docs/spec/example-model.md#card-tools),
//! [card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)): `core.card.menu` asks the plugin of a new tab under a tool,
//! `core.card.tools` lists the tools that the head folds into ⋯, `core.card.tab-list` lists the tabs of a card, `core.space.apps`
//! lists the tabs of the space by card while a card is fullscreen, `core.card.fullscreen` presents a card across the plane,
//! `core.card.close` closes a card, `core.tab.close` closes a tab, `core.group.leader` makes a card the leader of its level,
//! `core.group.menu` opens the close menu of a group card, `core.group.dissolve` replaces a group card with its members, and
//! `core.card.add-tab`, `core.card.split` and `core.group.create`, which the picks of the menus of the tools run, add a tab, a card
//! beside a card and a group of a card ([group cards](../../../docs/spec/groups.md#commands)). The lists stand in the selection layer of the window, which `core.picker.pick` and `core.picker.close` answer and the status
//! `core.picker` reports. The commands read the plane of the shown space and the elements of the last frame, under which a layer
//! stands, and run as the page and the workbench of the mygo host run them.

use std::collections::HashMap;

use gpui_kit::{Bounds, IntoElement, Pixels, Size};
use serde_json::{Value, json};

use crate::{
    binder::{Binder, Press},
    cards::{drawn_plane, group_focus, head_tool_states, shown_cards, space_tree},
    commands::ModelCommand,
    components::{drawn_icon, plane_map, plugin_icon},
    components_cards::{CARD_TOOLS, overlay_tip},
    components_picker::{PickerItem, PickerPlace, PickerRow, picker_menu, picker_size},
    declarations::declarations,
    layout::{card_data, groups::GroupTree, spaces::space_tab_ids, tree::is_place},
    modified_settle::unsaved_text,
    notices::SideNotice,
    platform::MAC_KEYS,
    plugins::LoadedPlugin,
    projects::issue_id,
    shell::{Draw, Model, Project, Screen},
    shortcuts::keystroke,
    tab_errors::{TabError, save_failed},
};

/// CARD_COMMANDS are the commands that [Model::card_command] runs.
pub const CARD_COMMANDS: [&str; 18] = [
    "core.card.focus",
    "core.card.menu",
    "core.card.empty-add",
    "core.card.tools",
    "core.card.tab-list",
    "core.space.apps",
    "core.card.fullscreen",
    "core.card.close",
    "core.tab.close",
    "core.group.leader",
    "core.group.menu",
    "core.group.dissolve",
    "core.picker.pick",
    "core.picker.close",
    "core.picker.focus",
    "core.card.add-tab",
    "core.card.split",
    "core.group.create",
];

/// GroupRequests holds by space id the answer of each request of `core.group.create` that the space answered while the window is
/// open; none of them is stored ([idempotency](../../../docs/spec/groups.md#idempotency)).
pub type GroupRequests = HashMap<String, HashMap<String, Value>>;

/// The refusal of a `request` of `core.group.create` that is no text of 1 to 128 characters.
const REQUEST_REFUSAL: &str = "core.group.create: request must be a string of 1 to 128 characters";

/// The question of the add menu of a card, which asks the plugin of a new tab.
const ADD_ASK: &str = "새 탭에 무엇을 띄울까";

/// The question of the split menus of a card, which ask the plugin of the tab of a new card.
const PLACE_ASK: &str = "새 위치에 무엇을 띄울까";

/// TAB is the element name of a tab of a card head, at which the question of a modified tab stands.
const TAB: &str = "core.card.tab";

/// The question of a close of a tab with changes that are not saved, after the name of the tab.
const UNSAVED_ASK: &str = "탭에 저장하지 않은 변경이 있습니다";

/// The question about a section surface with changes that are not saved, after the name of the section.
pub(crate) const SECTION_ASK: &str = "섹션에 저장하지 않은 변경이 있습니다";

/// UNSAVED_ANSWERS are the keys and the names of the answers of the question of a modified tab: Close without saving closes the tab and
/// discards its changes, and Do not close keeps it; Save and close comes first for a plugin that declares `surface.save`
/// ([SAVE_ANSWER], [tab reports](../../../docs/spec/plugins.md#tab-reports)).
const UNSAVED_ANSWERS: [(&str, &str); 2] =
    [("discard", "저장하지 않고 닫기"), ("keep", "닫지 않기")];

/// APPLY_ANSWERS are the keys and the names of the answers of the question of a modified tab before the apply of a plugin change:
/// Apply without saving leaves the changes of the tab to the new start, and Do not apply keeps the workbench
/// ([applying a change](../../../docs/spec/installation.md#applying-a-change)). Save and apply comes first for a plugin that declares
/// `surface.save` ([APPLY_SAVE_ANSWER]).
const APPLY_ANSWERS: [(&str, &str); 2] =
    [("discard", "저장하지 않고 적용"), ("keep", "적용하지 않기")];

/// SAVE_ANSWER is the key and the name of the answer 저장하고 닫기 of the question of a modified tab whose plugin declares `surface.save`,
/// which runs the save command on the surface and closes the tab when it saved
/// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
const SAVE_ANSWER: (&str, &str) = ("save", "저장하고 닫기");

/// APPLY_SAVE_ANSWER is the key and the name of the answer 저장하고 적용 of the question before the apply of a plugin change, which
/// saves as [SAVE_ANSWER] does and goes on with the apply ([applying a change](../../../docs/spec/installation.md#applying-a-change)).
const APPLY_SAVE_ANSWER: (&str, &str) = ("save", "저장하고 적용");

/// MENUS are the menus of `core.card.menu`: the menu, the key of its tool in the ⋯ menu, the element name of its tool and the side
/// that a split of the menu takes. The tool of a group header is named as in [GROUP_MENUS].
const MENUS: [(&str, &str, &str, Option<&str>); 5] = [
    ("add", "add", "core.card.add", None),
    ("split-x", "x", "core.card.split-x", Some("right")),
    ("split-y", "y", "core.card.split-y", Some("bottom")),
    ("group-x", "gx", "core.card.group-x", Some("right")),
    ("group-y", "gy", "core.card.group-y", Some("bottom")),
];

/// GROUP_MENUS are the element names of the tools of a group header that open the menus of `core.card.menu`; a group header holds no
/// add button ([headers](../../../docs/spec/groups.md#headers)).
const GROUP_MENUS: [(&str, &str); 4] = [
    ("split-x", "core.group.split-x"),
    ("split-y", "core.group.split-y"),
    ("group-x", "core.group.group-x"),
    ("group-y", "core.group.group-y"),
];

/// LayerItem is an item of the selection layer: its key, its name, the asset path of the icon that its icon slot draws or None for an
/// empty slot, the mark at its end, whether it is active and the id of the heading that it stands under in a layer of groups.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerItem {
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
    pub mark: String,
    pub active: bool,
    pub group: Option<String>,
}

/// LayerGroup is a heading of a layer of groups: the card that it names, its name, its depth in the slicing tree and the asset path
/// of the map of the plane with its card filled.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerGroup {
    pub id: String,
    pub name: String,
    pub depth: usize,
    pub map: String,
}

/// Pick is what a pick of an item of the layer runs with its key: the plugin of a new tab for the tool of that key in the menu of a
/// tool, a tool of the ⋯ menu or, for the key `overlay-<index>`, the folded overlay toggle of that index, whose `core.tab.overlay`
/// params it holds, a tab of the tab list, a tab of the space apps, whose key is `<card>/<tab>`, or the close or the dissolve of the
/// group card of the close menu of a group, the answer to the question of the modified tab tab, whose discard runs then, or the
/// command of an item of the context menu of a surface, which runs on that surface.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Unsaved { tab: String, then: Unsaved },
    Plugin(&'static str),
    Tool(Vec<Value>),
    Tab,
    SpaceTab,
    Group,
    Surface(String),
}

/// Unsaved is what the discard of the question of a modified tab runs: the close of the tab, the close of the card that asked it, or
/// the next question of a removal or of the apply of a plugin change ([modified tabs](crate::modified_tabs)), which closes nothing
/// itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Unsaved {
    Tab,
    Card(String),
    Settle,
    Apply,
}

/// SurfaceSave is the save that the answer 저장하고 닫기 or 저장하고 적용 of the question of the modified tab tab started: the save
/// command of the plugin of the tab, which runs on the surface of the tab, and what follows a save that leaves the tab unmodified.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceSave {
    pub tab: String,
    pub command: String,
    pub then: Unsaved,
}

/// Picker is the open selection layer of a window: its question, its items and headings, the card whose head opened it, the
/// element name of its anchor in that head, whether it stands on the start edge of the anchor, the bounds of the anchor when it
/// opened, what its pick runs, and the item that `core.picker.focus` gave the keyboard focus of the layer, or None while the item
/// that took the focus when the layer opened holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    pub title: String,
    pub items: Vec<LayerItem>,
    pub groups: Vec<LayerGroup>,
    pub card: String,
    pub anchor: &'static str,
    pub start: bool,
    pub opened_at: Bounds<Pixels>,
    pub pick: Pick,
    pub focus: Option<usize>,
}

impl Picker {
    /// focused returns the index of the item that holds the keyboard focus of the layer: the item that `core.picker.focus` gave it,
    /// or the active item, or the first item when none is active, as the layer of the page takes the focus when it opens; None for
    /// a layer without items.
    pub fn focused(&self) -> Option<usize> {
        self.focus
            .or_else(|| self.items.iter().position(|item| item.active))
            .or_else(|| (!self.items.is_empty()).then_some(0))
    }
}

impl Model {
    /// card_command runs the command command of [CARD_COMMANDS] with params on the shown space, whose plane the last frame drew at
    /// the size plane and whose elements record into binder, and returns its answer. A command of a card refuses a window that
    /// shows no project with `no project is shown`, an id that is no card of the plane with `no card <id>` and a change of the layout
    /// while a card is fullscreen with the refusal of a fullscreen layout.
    pub fn card_command(
        &mut self,
        command: &str,
        params: &Value,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        // Every caller passes params that the declared schema of command took: perform and answer check them, and the pick of a
        // menu item checks the params that it builds. The schema requires each member that text reads as a text, so its error
        // reports a declaration that differs from this reading.
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{command}: the parameter {key} is no text"))
        };
        match command {
            "core.picker.close" => {
                self.picker = None;
                return Ok(Value::Null);
            }
            "core.picker.focus" => {
                let step = match params["step"].as_i64() {
                    Some(step @ (-1 | 1)) => step,
                    _ => return Err(format!("{command}: the parameter step is not -1 or 1")),
                };
                return self.focus_item(step);
            }
            "core.picker.pick" => {
                let index = params["index"]
                    .as_i64()
                    .ok_or_else(|| format!("{command}: the parameter index is no number"))?;
                return self.pick_item(index, binder, plane);
            }
            "core.group.leader" => return self.lead(&text("card")?, plane),
            "core.group.menu" => return self.group_menu(&text("group")?, binder, plane),
            "core.group.dissolve" => return self.dissolve_group(&text("group")?, plane),
            "core.tab.close" => return self.close_tab(&text("tab")?, binder, plane),
            "core.card.add-tab" => {
                return self.add_tab(
                    &text("card")?,
                    &text("plugin")?,
                    params.get("params"),
                    plane,
                );
            }
            "core.card.split" => {
                return self.split_card(
                    &text("card")?,
                    &text("side")?,
                    &text("plugin")?,
                    None,
                    plane,
                );
            }
            "core.group.create" => return self.create_group(params, plane),
            "core.card.focus" if params["card"].is_null() => return self.focus_card(None),
            _ => {}
        }
        let card = text("card")?;
        let tree = self.plane_tree(plane)?;
        pane_card(&tree, &card)?;
        match command {
            "core.card.focus" => self.focus_card(Some((&tree, &card))),
            "core.card.menu" => self.card_menu(&tree, &card, &text("menu")?, binder),
            "core.card.empty-add" => self.empty_card_menu(&tree, &card, binder),
            "core.card.tools" => self.card_tools(&tree, &card, binder),
            "core.card.tab-list" => self.tab_list(&tree, &card, binder),
            "core.space.apps" => self.space_apps(&tree, &card, binder),
            "core.card.fullscreen" => self.toggle_fullscreen(&tree, &card),
            "core.card.close" => self.close_card(tree, &card, binder),
            _ => Err(format!("{command} is no command of the card head")),
        }
    }

    /// plane_tree returns the group tree of the shown space on the plane of the size plane, or `no project is shown` while the
    /// project home stands in front, the window shows no project or the window has drawn no plane.
    pub(crate) fn plane_tree(&self, plane: Option<Size<Pixels>>) -> Result<GroupTree, String> {
        let none = || "no project is shown".to_string();
        if self.screen() == Screen::Home {
            return Err(none());
        }
        let (Some(project), Some(plane)) = (self.opened(), plane) else {
            return Err(none());
        };
        let applied = self.look()?.ok_or_else(none)?;
        space_tree(project, applied.gap, plane)
            .ok_or_else(none)?
            .map_err(|error| format!("{}: {error}", project.title))
    }

    /// shown_fullscreen returns the fullscreen card or group card when it is one of tree.
    pub(crate) fn shown_fullscreen(&self, tree: &GroupTree) -> Option<String> {
        self.fullscreen.clone().filter(|id| tree.holds(id))
    }

    /// changeable refuses a change of the layout of the card id while a card of tree is fullscreen.
    pub(crate) fn changeable(&self, tree: &GroupTree, id: &str) -> Result<(), String> {
        match self.shown_fullscreen(tree) {
            Some(shown) => Err(layout_held(id, &shown)),
            None => Ok(()),
        }
    }

    /// anchor returns the bounds in the window of the element name that the head of the card id of tree drew in the last frame,
    /// the element of the name whose centre lies in the rectangle of the card in the plane that binder recorded, or for a group card
    /// in its header, the band of `head-h` at the top of its rectangle.
    pub fn anchor(
        &self,
        binder: &Binder,
        tree: &GroupTree,
        name: &str,
        id: &str,
    ) -> Option<Bounds<Pixels>> {
        self.anchor_at(binder, tree, (name, 0), id)
    }

    /// tab_anchor returns the bounds in the window of the tab tab that the head of the card id of tree drew in the last frame.
    fn tab_anchor(
        &self,
        binder: &Binder,
        tree: &GroupTree,
        id: &str,
        tab: &str,
    ) -> Option<Bounds<Pixels>> {
        let index = card_data::tabs_of(&card_data_of(tree, id))
            .iter()
            .position(|held| held["id"] == tab)?;
        self.anchor_at(binder, tree, (TAB, index), id)
    }

    /// anchor_at returns the bounds of the element of anchor, the name and the index among the elements of that name, that the head
    /// of the card id of tree drew in the last frame, as [Model::anchor] finds them.
    fn anchor_at(
        &self,
        binder: &Binder,
        tree: &GroupTree,
        (name, index): (&str, usize),
        id: &str,
    ) -> Option<Bounds<Pixels>> {
        let plane = drawn_plane(binder)?;
        let fullscreen = self.shown_fullscreen(tree);
        let (_, mut rect) = shown_cards(tree, fullscreen.as_deref())
            .into_iter()
            .find(|(card, _)| card == id)?;
        if tree.is_group(id) {
            rect.h = rect.h.min(tree.head());
        }
        let inside = |bounds: &Bounds<Pixels>| {
            let centre = bounds.center();
            let x = f64::from(f32::from(centre.x - plane.origin.x));
            let y = f64::from(f32::from(centre.y - plane.origin.y));
            x >= rect.x && x < rect.x + rect.w && y >= rect.y && y < rect.y + rect.h
        };
        binder
            .tree()
            .into_iter()
            .filter(|element| element.name == name)
            .filter_map(|element| element.bounds)
            .filter(inside)
            .nth(index)
    }

    /// picker_anchor returns the bounds of the anchor of the open layer in the last frame, or None when the layer is closed or the
    /// last frame drew no anchor of it.
    pub fn picker_anchor(
        &self,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Option<Bounds<Pixels>> {
        let picker = self.picker.as_ref()?;
        // silent: a plane whose tree does not read has no anchor bounds; the drawing of the plane reports the error of the tree.
        let tree = self.plane_tree(plane).ok()?;
        match &picker.pick {
            // The question about a section stands at the section.
            Pick::Unsaved { tab, .. } => self
                .tab_anchor(binder, &tree, &picker.card, tab)
                .or_else(|| section_rect(binder, tab)),
            // The context menu of a surface stands at the point of the right click.
            Pick::Surface(_) => Some(picker.opened_at),
            _ => self.anchor(binder, &tree, picker.anchor, &picker.card),
        }
    }

    /// toggled closes the open layer of the anchor name of the card id and returns whether it was open.
    fn toggled(&mut self, name: &str, id: &str) -> bool {
        let open = self
            .picker
            .as_ref()
            .is_some_and(|picker| picker.anchor == name && picker.card == id);
        if open {
            self.picker = None;
        }
        open
    }

    /// card_menu runs `core.card.menu {card, menu}`: it opens the menu of the tool menu of the card id under its tool, which asks the
    /// plugin of the new tab, and closes it when it is open there. A menu other than add, split-x, split-y, group-x and group-y, the
    /// add menu of a group card, a tool that the head does not show and a disabled tool are refused.
    fn card_menu(
        &mut self,
        tree: &GroupTree,
        id: &str,
        menu: &str,
        binder: &Binder,
    ) -> Result<Value, String> {
        self.changeable(tree, id)?;
        let (_, key, name, _) = MENUS
            .iter()
            .find(|(known, ..)| *known == menu)
            .ok_or_else(|| format!("unknown menu {menu}"))?;
        let name = match tree.is_group(id) {
            false => *name,
            // A group header holds no add button: a group card holds no tab (docs/spec/groups.md#headers).
            true => GROUP_MENUS
                .iter()
                .find(|(known, _)| *known == menu)
                .map(|(_, name)| *name)
                .ok_or_else(|| format!("card {id} is a group; a group header has no add menu"))?,
        };
        let at = self
            .anchor(binder, tree, name, id)
            .ok_or_else(|| format!("card {id} has no {menu} button"))?;
        // The command is the press of the button, and a disabled button takes no press.
        if head_tool_states(tree, id, None)
            .iter()
            .any(|tool| tool.key == *key && !tool.enabled)
        {
            return Err(format!("card {id} cannot {menu}"));
        }
        if !self.toggled(name, id) {
            self.plugin_menu(id, key, name, at);
        }
        Ok(Value::Null)
    }

    /// empty_card_menu runs `core.card.empty-add {card}`: it opens the add menu of the empty card id under the button of its body and
    /// closes it when it is open there ([empty card](../../../docs/spec/example-model.md#empty-card)). The menu is the one of the add
    /// tool of the head, and the card takes the focus, as a press on the card gives it. A group card is no card, a card that holds a
    /// tab is refused with `card <id> is not empty`, and a fullscreen layout with the refusal of `core.card.menu`.
    fn empty_card_menu(
        &mut self,
        tree: &GroupTree,
        id: &str,
        binder: &Binder,
    ) -> Result<Value, String> {
        const NAME: &str = "core.card.empty-add";
        if tree.is_group(id) {
            return Err(format!("no card {id}"));
        }
        if !card_data::tabs_of(&card_data_of(tree, id)).is_empty() {
            return Err(format!("card {id} is not empty"));
        }
        self.changeable(tree, id)?;
        let at = self
            .anchor(binder, tree, NAME, id)
            .ok_or_else(|| format!("card {id} has no empty state"))?;
        if !self.toggled(NAME, id) {
            self.focus_card(Some((tree, id)))?;
            self.plugin_menu(id, "add", NAME, at);
        }
        Ok(Value::Null)
    }

    /// plugin_menu opens under the anchor name of the card id, at the bounds at, the menu that asks the plugin of the new tab of the
    /// tool key: one item for each loaded plugin with a surface.
    fn plugin_menu(&mut self, id: &str, key: &str, name: &'static str, at: Bounds<Pixels>) {
        let tool = MENUS
            .iter()
            .map(|(_, tool, ..)| *tool)
            .find(|tool| *tool == key)
            .expect("the key of a tool menu is a key of MENUS");
        let items = self
            .plugins
            .iter()
            .filter(|plugin| plugin.surface)
            .map(|plugin| LayerItem {
                key: plugin.id.clone(),
                name: plugin.name.clone(),
                icon: plugin.icon.as_deref().map(plugin_icon),
                // default: a plugin without a mark draws the empty mark.
                mark: plugin.mark.clone().unwrap_or_default(),
                active: false,
                group: None,
            })
            .collect();
        self.picker = Some(Picker {
            title: if tool == "add" { ADD_ASK } else { PLACE_ASK }.to_string(),
            items,
            groups: Vec::new(),
            card: id.to_string(),
            anchor: name,
            start: false,
            opened_at: at,
            pick: Pick::Plugin(tool),
            focus: None,
        });
    }

    /// card_tools runs `core.card.tools {card}`: it opens under ⋯ of the card id the menu of the toggles of the overlays that its
    /// head folds, under their tooltips, and of the enabled tools that its head does not show, under their titles, each in their
    /// order, and closes it when it is open there. A head that shows no ⋯ is refused.
    fn card_tools(&mut self, tree: &GroupTree, id: &str, binder: &Binder) -> Result<Value, String> {
        const NAME: &str = "core.card.tools";
        let at = self
            .anchor(binder, tree, NAME, id)
            .ok_or_else(|| format!("card {id} has no tool menu button"))?;
        if self.toggled(NAME, id) {
            return Ok(Value::Null);
        }
        // The head reports which tools its stage hides: in the stage menu it keeps the fullscreen toggle and the pressed leader
        // tool beside ⋯, and in the stage all it hides every tool. A group header reports as the head of a content card does.
        let header = match tree.is_group(id) {
            true => "core.group.header",
            false => "core.card.header",
        };
        let acts = binder
            .reported(header, id)
            .ok_or_else(|| format!("card {id} has no tool menu button"))?;
        // A head that folded its overlay toggles lists them first, in their order, under their tooltips
        // ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)); a group header has none.
        let folded = match acts["overlays"] == "menu" {
            true => self.head_overlays(&card_data_of(tree, id)),
            false => None,
        };
        let (toggles, mut items): (Vec<Value>, Vec<LayerItem>) = folded
            .map(|(tab, states)| {
                states
                    .into_iter()
                    .enumerate()
                    .map(|(index, overlay)| {
                        let params = json!({"tab": tab, "overlay": overlay.overlay, "shown": !overlay.shown});
                        let item = LayerItem {
                            key: format!("overlay-{index}"),
                            name: overlay_tip(&overlay.label, overlay.shown),
                            // The toggle shows its label and no icon, so its item draws none.
                            icon: None,
                            mark: String::new(),
                            active: overlay.shown,
                            group: None,
                        };
                        (params, item)
                    })
                    .unzip()
            })
            // default: a head that shows its toggles, or a card without a shown tab of a loaded plugin, folds no toggle.
            .unwrap_or_default();
        let fullscreen = self.shown_fullscreen(tree);
        items.extend(
            head_tool_states(tree, id, fullscreen.as_deref())
                .into_iter()
                .filter(|tool| tool.enabled && acts[tool.status]["hidden"] == true)
                .map(|tool| LayerItem {
                    key: tool.key.to_string(),
                    name: tool.title,
                    icon: Some(item_icon(tool.icon)),
                    mark: String::new(),
                    active: tool.pressed == Some(true),
                    group: None,
                }),
        );
        self.picker = Some(Picker {
            title: CARD_TOOLS.to_string(),
            items,
            groups: Vec::new(),
            card: id.to_string(),
            anchor: NAME,
            start: false,
            opened_at: at,
            pick: Pick::Tool(toggles),
            focus: None,
        });
        Ok(Value::Null)
    }

    /// tab_list runs `core.card.tab-list {card}`: it opens under ≡ of the card id the list of its tabs, the shown tab active, and
    /// closes it when it is open there. A head that shows no ≡ is refused.
    fn tab_list(&mut self, tree: &GroupTree, id: &str, binder: &Binder) -> Result<Value, String> {
        const NAME: &str = "core.card.tab-list";
        let at = self
            .anchor(binder, tree, NAME, id)
            .ok_or_else(|| format!("card {id} has no tab list button"))?;
        if self.toggled(NAME, id) {
            return Ok(Value::Null);
        }
        let data = card_data_of(tree, id);
        let active = card_data::active_tab(&data).map(|tab| tab["id"].clone());
        let items: Vec<LayerItem> = card_data::tabs_of(&data)
            .iter()
            .map(|tab| LayerItem {
                // default: the stored tab check does not require a text id, so a tab without one is keyed by the empty id.
                key: tab["id"].as_str().unwrap_or_default().to_string(),
                name: card_data::tab_name(
                    tab,
                    None,
                    tab["id"]
                        .as_str()
                        .is_some_and(|id| self.modified.contains(id)),
                ),
                icon: self.tab_icon(tab),
                mark: String::new(),
                active: active.as_ref() == Some(&tab["id"]),
                group: None,
            })
            .collect();
        self.picker = Some(Picker {
            title: format!("탭 {}개", items.len()),
            items,
            groups: Vec::new(),
            card: id.to_string(),
            anchor: NAME,
            start: true,
            opened_at: at,
            pick: Pick::Tab,
            focus: None,
        });
        Ok(Value::Null)
    }

    /// space_apps runs `core.space.apps {card}`: it opens under the space apps button of the fullscreen card id the list of every
    /// tab of the space, one group for each content card in the order of the slicing tree, and closes it when it is open there. A
    /// card that is not fullscreen is refused.
    fn space_apps(&mut self, tree: &GroupTree, id: &str, binder: &Binder) -> Result<Value, String> {
        const NAME: &str = "core.card.space-apps";
        if self.shown_fullscreen(tree).as_deref() != Some(id) {
            return Err(format!("card {id} is not fullscreen"));
        }
        let at = self
            .anchor(binder, tree, NAME, id)
            .ok_or_else(|| format!("card {id} has no space apps button"))?;
        if self.toggled(NAME, id) {
            return Ok(Value::Null);
        }
        let mut order = Vec::new();
        sliced(&tree.stored()["state"]["root"], 0, &mut order);
        let grid = tree.grid();
        let rects: Vec<(f64, f64, f64, f64)> = order
            .iter()
            .map(|(card, _)| {
                grid.rects()
                    .into_iter()
                    .find(|(rect_card, _)| rect_card == card)
                    .map_or((0., 0., 0., 0.), |(_, rect)| {
                        (rect.x, rect.y, rect.w, rect.h)
                    })
            })
            .collect();
        let mut groups = Vec::new();
        let mut items = Vec::new();
        for (index, (card, cuts)) in order.iter().enumerate() {
            groups.push(LayerGroup {
                id: card.clone(),
                name: format!("카드 {}", index + 1),
                depth: cuts.saturating_sub(1),
                map: plane_map(&rects, (grid.width(), grid.height()), index),
            });
            let data = card_data_of(tree, card);
            let active = card_data::active_tab(&data).map(|tab| tab["id"].clone());
            for tab in card_data::tabs_of(&data) {
                // default: the stored tab check does not require a text id, so a tab without one is keyed by the empty id.
                let tab_id = tab["id"].as_str().unwrap_or_default();
                items.push(LayerItem {
                    key: format!("{card}/{tab_id}"),
                    name: card_data::tab_name(&tab, None, false),
                    icon: self.tab_icon(&tab),
                    mark: String::new(),
                    active: card == id && active.as_ref() == Some(&tab["id"]),
                    group: Some(card.clone()),
                });
            }
        }
        self.picker = Some(Picker {
            title: format!("스페이스 앱 {}개", items.len()),
            items,
            groups,
            card: id.to_string(),
            anchor: NAME,
            start: true,
            opened_at: at,
            pick: Pick::SpaceTab,
            focus: None,
        });
        Ok(Value::Null)
    }

    /// focus_card runs `core.card.focus {card}` with the plane tree and the card id of card, or with None for `{card: null}`, as the
    /// page focuses a card: null clears the focus and keeps the fullscreen card, a group card focuses its first content card, and a
    /// focus of a card that the fullscreen card hides, a card that is neither the fullscreen card nor inside the fullscreen group card,
    /// restores the arrangement first ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen),
    /// [focus](../../../docs/spec/groups.md#focus)).
    pub(crate) fn focus_card(&mut self, card: Option<(&GroupTree, &str)>) -> Result<Value, String> {
        let focused = match card {
            None => None,
            Some((tree, id)) => {
                // A content card is the first content card inside itself.
                let id = tree
                    .content_inside(id)
                    .into_iter()
                    .next()
                    .ok_or_else(|| format!("card {id} holds no content card"))?;
                let hidden = self
                    .shown_fullscreen(tree)
                    .is_some_and(|shown| !tree.content_inside(&shown).contains(&id));
                if hidden {
                    self.picker = None;
                    self.fullscreen = None;
                }
                Some(id)
            }
        };
        self.shown_layout_mut()?["focusedId"] = focused.clone().map_or(Value::Null, Value::from);
        // Focusing a card marks its notices read ([places](../../../docs/spec/notifications.md#places)).
        if let Some(id) = &focused {
            self.read_card_notices(id);
        }
        Ok(Value::Null)
    }

    /// toggle_fullscreen runs `core.card.fullscreen {card}`: it presents the content card or the group card id across the plane, a
    /// group card with the cards inside it laid out as if it were the whole space, or restores the arrangement when it is fullscreen
    /// ([card commands on a group card](../../../docs/spec/groups.md#card-commands-on-a-group-card)).
    fn toggle_fullscreen(&mut self, tree: &GroupTree, id: &str) -> Result<Value, String> {
        self.picker = None;
        self.fullscreen = match self.shown_fullscreen(tree).as_deref() == Some(id) {
            true => None,
            false => Some(id.to_string()),
        };
        Ok(Value::Null)
    }

    /// close_card runs `core.card.close {card}` on the plane of tree: it closes the card id with every card inside it, stores the
    /// layout, clears the focus that a closed card held, and answers `{closed: true}`. A card that the layout cannot close is refused
    /// with `card <id> cannot close`. While a tab inside it is modified, the close asks the question of the first one at that tab
    /// instead and answers `{closed: false}` ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    fn close_card(
        &mut self,
        mut tree: GroupTree,
        id: &str,
        binder: &Binder,
    ) -> Result<Value, String> {
        self.changeable(&tree, id)?;
        let held: Vec<(String, Value)> = tree
            .content_inside(id)
            .iter()
            .flat_map(|card| {
                card_data::tabs_of(&card_data_of(&tree, card))
                    .into_iter()
                    .map(|tab| (card.clone(), tab))
            })
            .collect();
        if let Some((card, tab)) = held.iter().find(|(_, tab)| {
            tab["id"]
                .as_str()
                .is_some_and(|tab| self.modified.contains(tab))
        }) {
            return self.ask_unsaved(&tree, card, tab, Unsaved::Card(id.to_string()), binder);
        }
        // The modified sections of the sides of those cards are asked about after the tabs, by a settle that the shell runs, which
        // closes the card when each question proceeds.
        if self.holds_modified_sections(&tree, id) {
            self.card_settle = Some(id.to_string());
            return Ok(json!({"closed": false}));
        }
        let tabs: Vec<String> = held
            .iter()
            .filter_map(|(_, tab)| tab["id"].as_str().map(str::to_string))
            .collect();
        let closed = tree
            .close(id)
            .map_err(|_| format!("card {id} cannot close"))?;
        self.store_layout(&tree, &closed)?;
        for tab in tabs {
            self.overlays_open.remove(&tab);
            self.modified.remove(&tab);
            self.directories.remove(&tab);
            self.tab_errors.remove(&tab);
            self.closed_tabs.insert(tab);
        }
        Ok(json!({"closed": true}))
    }

    /// ask_unsaved opens at the tab tab of the card card of tree the question that the tab <name> holds unsaved changes with the answers
    /// Close without saving and Do not close, or Apply without saving and Do not apply for the apply of a plugin change, whose
    /// discard runs then, after Save and close or Save and apply when the plugin of the tab declares `surface.save`, and answers `{closed: false}`; a question that is open for the tab is asked again as the one question of the layer. A tab that the last
    /// frame did not draw is refused, since the question stands at the tab ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) fn ask_unsaved(
        &mut self,
        tree: &GroupTree,
        card: &str,
        tab: &Value,
        then: Unsaved,
        binder: &Binder,
    ) -> Result<Value, String> {
        // default: the stored tab check does not require a text id, so a tab without one is keyed by the empty id.
        let id = tab["id"].as_str().unwrap_or_default().to_string();
        let at = self
            .tab_anchor(binder, tree, card, &id)
            .ok_or_else(|| format!("tab {id} is not drawn"))?;
        let title = format!("{} {UNSAVED_ASK}", card_data::tab_name(tab, None, false));
        // default: a tab without a plugin offers no save answer.
        let plugin = tab["plugin"].as_str().unwrap_or_default().to_string();
        self.ask_surface(title, &plugin, card.to_string(), at, id, then);
        Ok(json!({"closed": false}))
    }

    /// ask_surface opens the question title about the modified surface surface of plugin at the bounds at, in the card card or none
    /// (empty) for a window sidebar: Save and close first when plugin declares `surface.save`, then Close without saving and Do not
    /// close, or the answers of the apply of a plugin change for then [Unsaved::Apply]; its discard runs then.
    pub(crate) fn ask_surface(
        &mut self,
        title: String,
        plugin: &str,
        card: String,
        at: Bounds<Pixels>,
        surface: String,
        then: Unsaved,
    ) {
        let (answers, save_answer) = match then {
            Unsaved::Apply => (APPLY_ANSWERS, APPLY_SAVE_ANSWER),
            _ => (UNSAVED_ANSWERS, SAVE_ANSWER),
        };
        // The save answer comes first and only for a plugin that declares surface.save.
        let save = self.save_of(plugin).map(|_| save_answer);
        self.picker = Some(Picker {
            title,
            items: save
                .into_iter()
                .chain(answers)
                .map(|(key, name)| LayerItem {
                    key: key.to_string(),
                    name: name.to_string(),
                    icon: None,
                    mark: String::new(),
                    active: false,
                    group: None,
                })
                .collect(),
            groups: Vec::new(),
            card,
            anchor: TAB,
            start: true,
            opened_at: at,
            pick: Pick::Unsaved { tab: surface, then },
            focus: None,
        });
    }

    /// surface_plugin returns the plugin of the surface surface: the plugin of a tab that the window holds, or the plugin that
    /// declares the section of a section surface `<space id>/<sidebar id>/<section id>`, or None.
    pub(crate) fn surface_plugin(&self, surface: &str) -> Option<String> {
        if let Some(tab) = self.window_tab(surface) {
            return tab["plugin"].as_str().map(str::to_string);
        }
        let (_, section) = surface.rsplit_once('/')?;
        self.loaded_section(section)
            .map(|(plugin, _)| plugin.to_string())
    }

    /// save_of returns the save command that the plugin plugin declares with `surface.save`, or None for a plugin without one.
    pub fn save_of(&self, plugin: &str) -> Option<String> {
        self.plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .and_then(|loaded| loaded.save.clone())
    }

    /// save_answered takes ran, the answer of the save command of save on the surface of its tab. A command that succeeds and leaves
    /// the tab unmodified runs what follows the save: the close of the tab or of the card, or the next question of a settle. A
    /// refused command shows `저장하지 못했습니다 · <command>: <error>` and a command that leaves the tab modified the text of
    /// [unsaved_text](crate::modified_settle::unsaved_text) as the error of the tab, which stays; a tab that left the window while
    /// it saved shows that error as an error of `tabs` ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub fn save_answered(
        &mut self,
        save: &SurfaceSave,
        ran: Result<Value, String>,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        if self.saving.as_deref() == Some(save.tab.as_str()) {
            self.saving = None;
        }
        let tab = self.window_tab(&save.tab).is_some();
        // A section surface stays while the shown space draws its section; its failure is an error notice of its sidebar, titled
        // with the name of the section, whose card is that of a card sidebar and null for a window sidebar
        // ([sidebar notice](../../../docs/spec/notifications.md#sidebar-notice)).
        let seat = match tab {
            true => None,
            false => self.space_sidebars(plane)?.into_iter().find_map(|sidebar| {
                let section = sidebar
                    .sections
                    .iter()
                    .find(|section| section.surface_id == save.tab)?;
                let card = match sidebar.window {
                    true => None,
                    false => sidebar
                        .sidebar
                        .rsplit_once(':')
                        .map(|(card, _)| card.to_string()),
                };
                Some(SideNotice {
                    sidebar: sidebar.sidebar.clone(),
                    card,
                    plugin: section.plugin.clone(),
                    kind: "error".to_string(),
                    title: section.section.name.clone(),
                    text: String::new(),
                    actions: Vec::new(),
                    cause: None,
                })
            }),
        };
        let present = tab || seat.is_some();
        let failure = match ran {
            Err(cause) => Some(save_failed(&save.command, &cause)),
            Ok(_) if present && self.modified.contains(&save.tab) => Some(TabError {
                text: unsaved_text(&save.command, if tab { "tab" } else { "section" }),
                cause: None,
            }),
            Ok(_) => None,
        };
        match (failure, present) {
            (Some(error), true) if tab => {
                self.set_tab_error(&save.tab, Some(error));
                return Ok(Value::Null);
            }
            (Some(error), true) => {
                if let Some(notice) = seat {
                    self.give_sidebar_notice(SideNotice {
                        text: error.text,
                        cause: error.cause,
                        ..notice
                    })?;
                }
                return Ok(Value::Null);
            }
            // A tab that left the window while it saved has no card any more, and a section that left its sidebar no sidebar, so the
            // error display of the window shows the failure.
            (Some(error), false) => {
                return Err(match error.cause {
                    Some(cause) => format!("{}; full cause: {cause}", error.text),
                    None => error.text,
                });
            }
            (None, false) => return Ok(Value::Null),
            (None, true) => {}
        }
        match &save.then {
            // The removal that asked goes on to its next question, as after Close without saving.
            Unsaved::Settle | Unsaved::Apply => {
                self.settled = Some(save.tab.clone());
                Ok(Value::Null)
            }
            Unsaved::Card(closed) => {
                let tree = self.plane_tree(plane)?;
                self.close_card(tree, closed, binder)
            }
            Unsaved::Tab => self.close_tab(&save.tab, binder, plane),
        }
    }

    /// set_modified keeps whether the surface of the tab holds changes that are not saved, as its report `tab.modified` states
    /// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub fn set_modified(&mut self, tab: &str, modified: bool) {
        match modified {
            true => self.modified.insert(tab.to_string()),
            false => self.modified.remove(tab),
        };
    }

    /// set_directory keeps the working directory that the surface of the tab reported with `tab.directory`, and removes it for None
    /// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub fn set_directory(&mut self, tab: &str, directory: Option<String>) {
        match directory {
            Some(directory) => self.directories.insert(tab.to_string(), directory),
            None => self.directories.remove(tab),
        };
    }

    /// source_origin returns the origin `{directory}` of a new tab beside the card id of tree: the directory that the source tab, the
    /// active tab of the card or, for a group card, of the first content card inside it, reported at this moment, or null when that
    /// tab reported none or the card has no active tab ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) fn source_origin(&self, tree: &GroupTree, id: &str) -> Value {
        let directory = tree
            .content_inside(id)
            .first()
            .and_then(|card| card_data::active_tab(&card_data_of(tree, card)))
            .and_then(|tab| {
                tab["id"]
                    .as_str()
                    .and_then(|tab| self.directories.get(tab))
                    .cloned()
            });
        json!({"directory": directory})
    }

    /// close_tab runs `core.tab.close {tab}` on the shown space of the plane of the size plane: the tab leaves its card, the card
    /// shows its first tab when the tab was shown, and a card that loses its last tab closes when the layout can close it and no
    /// card is fullscreen, and stays as an empty card otherwise. It answers `{closed: true}`; a tab that the shown space does not
    /// hold is refused. A modified tab asks its question instead and answers `{closed: false}`
    /// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) fn close_tab(
        &mut self,
        tab: &str,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let tree = self.plane_tree(plane)?;
        let card = tree
            .cards()
            .into_iter()
            .find(|card| {
                card_data::tabs_of(&card_data_of(&tree, card))
                    .iter()
                    .any(|held| held["id"] == tab)
            })
            .ok_or_else(|| format!("no tab {tab} in the shown space"))?;
        if self.modified.contains(tab) {
            let held = card_data::tabs_of(&card_data_of(&tree, &card))
                .into_iter()
                .find(|held| held["id"] == tab)
                .ok_or_else(|| format!("no tab {tab} in card {card}"))?;
            return self.ask_unsaved(&tree, &card, &held, Unsaved::Tab, binder);
        }
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], &card)
            .ok_or_else(|| format!("card {card} is not in the stored layout"))?;
        card_data::remove_tab(&mut node["data"], tab);
        card_data::settle_active_tab(&mut node["data"]);
        let empty = card_data::tabs_of(&node["data"]).is_empty();
        self.overlays_open.remove(tab);
        self.modified.remove(tab);
        self.directories.remove(tab);
        self.tab_errors.remove(tab);
        self.closed_tabs.insert(tab.to_string());
        self.withdraw_tab_notices(tab);
        if empty && self.shown_fullscreen(&tree).is_none() {
            let mut tree = self.plane_tree(plane)?;
            if let Ok(closed) = tree.close(&card) {
                self.store_layout(&tree, &closed)?;
            }
        }
        Ok(json!({"closed": true}))
    }

    /// lead runs `core.group.leader {card}`: it makes the card id the leader of its level, stores the layout when the leader
    /// changes, and answers `{card, group}` with the group card that holds the level, null for the root level. A card of another
    /// space of the shown project and a card that no space holds are refused.
    fn lead(&mut self, id: &str, plane: Option<Size<Pixels>>) -> Result<Value, String> {
        let mut tree = self.plane_tree(plane)?;
        if !tree.holds(id) {
            return Err(self.out_of_layout(id));
        }
        let level = tree.parent(id);
        if tree.leader(level.as_deref()).as_deref() != Some(id) {
            tree.lead(id)?;
            self.store_layout(&tree, &[])?;
        }
        Ok(json!({"card": id, "group": level}))
    }

    /// group_menu runs `core.group.menu {group}`: it opens the close menu of the group card id under the close button of its header,
    /// and closes it when it is open there ([headers](../../../docs/spec/groups.md#headers)). A card that the shown space does not
    /// hold, a content card, a window sidebar and a group card whose header the last frame did not draw with a close button are
    /// refused in the order of the page.
    fn group_menu(
        &mut self,
        id: &str,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        const NAME: &str = "core.group.close";
        let tree = self.plane_tree(plane)?;
        if !tree.holds(id) {
            return Err(self.out_of_layout(id));
        }
        if !tree.is_group(id) {
            return Err(format!("card {id} is not a group"));
        }
        // A fullscreen card refuses the menu, whose every item changes the layout.
        let owner = self.group_owner(id);
        let items = group_close_menu(
            id,
            self.shown_fullscreen(&tree).as_deref(),
            owner.as_deref(),
        )?;
        let at = self
            .anchor(binder, &tree, NAME, id)
            .ok_or_else(|| format!("group {id} has no close button"))?;
        if !self.toggled(NAME, id) {
            self.close_menu(id, NAME, at, items);
        }
        Ok(Value::Null)
    }

    /// close_menu opens under the anchor name of the group card id, at the bounds at, the close menu of the group with the items
    /// items (`group_close_menu`).
    fn close_menu(
        &mut self,
        id: &str,
        name: &'static str,
        at: Bounds<Pixels>,
        items: Vec<GroupCloseItem>,
    ) {
        let d = declarations();
        self.picker = Some(Picker {
            title: d.card_tool("group-menu").to_string(),
            items: items
                .into_iter()
                .map(|item| LayerItem {
                    key: item.key.to_string(),
                    name: item.name,
                    icon: None,
                    mark: String::new(),
                    active: false,
                    group: None,
                })
                .collect(),
            groups: Vec::new(),
            card: id.to_string(),
            anchor: name,
            start: false,
            opened_at: at,
            pick: Pick::Group,
            focus: None,
        });
    }

    /// dissolve_group runs `core.group.dissolve {group}`: it replaces the group card id with its members in the level that holds it,
    /// stores the layout and answers `{dissolved: true}`; a group card that the window dissolved while it is open answers the same
    /// and changes nothing ([idempotency](../../../docs/spec/groups.md#idempotency)). A card that the shown space does not hold, a
    /// card that is no group card and a fullscreen layout are refused in the order of the page.
    fn dissolve_group(&mut self, id: &str, plane: Option<Size<Pixels>>) -> Result<Value, String> {
        let answer = json!({"dissolved": true});
        if self.dissolved.contains(id) {
            return Ok(answer);
        }
        let mut tree = self.plane_tree(plane)?;
        if !tree.holds(id) {
            return Err(self.out_of_layout(id));
        }
        if !tree.is_group(id) {
            return Err(format!("card {id} is not a group"));
        }
        self.changeable(&tree, id)?;
        tree.dissolve(id)?;
        self.store_layout(&tree, &[])?;
        self.dissolved.insert(id.to_string());
        Ok(answer)
    }

    /// out_of_layout returns the refusal of the card id that the shown space does not hold: the other space of the shown project
    /// that holds it, or the layout of the window.
    pub(crate) fn out_of_layout(&self, id: &str) -> String {
        self.outside("card", id, &|root| {
            node_ids(root).iter().any(|held| held == id)
        })
    }

    /// outside returns the refusal of the kind `card` or `tab` with the id id that the shown space does not hold: the other space of
    /// the shown project whose stored root holds tells, or the layout of the window.
    pub(crate) fn outside(&self, kind: &str, id: &str, holds: &dyn Fn(&Value) -> bool) -> String {
        let elsewhere = self.opened().and_then(|project| {
            let record = &project.record;
            record["spaces"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|space| space["id"] != record["activeSpaceId"])
                .find(|space| holds(&space["layout"]["state"]["root"]))
                // default: the empty id stands for a space without a text id and names no space.
                .map(|space| space["id"].as_str().unwrap_or_default().to_string())
        });
        match elsewhere {
            Some(space) => format!("{kind} {id} is in space {space}, which is not active"),
            None => format!("{kind} {id} is not in the layout of window {}", self.window),
        }
    }

    /// shown_layout_mut returns the stored layout of the active space of the shown project.
    pub(crate) fn shown_layout_mut(&mut self) -> Result<&mut Value, String> {
        let shown = self.shown.clone();
        let project = self
            .projects
            .iter_mut()
            .find(|project| Some(&project.id) == shown.as_ref())
            .ok_or_else(|| "no project is shown".to_string())?;
        let active = project.record["activeSpaceId"].clone();
        let spaces = project.record["spaces"]
            .as_array_mut()
            .ok_or_else(|| format!("project {}: spaces is no list", project.id))?;
        // A record that names no active space shows its first space (Project::active_space).
        let at = spaces
            .iter()
            .position(|space| space["id"] == active)
            // default: an active id that names no space takes the first space.
            .unwrap_or(0);
        spaces
            .get_mut(at)
            .map(|space| &mut space["layout"])
            .ok_or_else(|| "the shown project has no space".to_string())
    }

    /// store_layout writes the layout of tree into the active space of the shown project, and clears its focus when one of closed,
    /// the cards that a close ended, held it.
    pub(crate) fn store_layout(
        &mut self,
        tree: &GroupTree,
        closed: &[String],
    ) -> Result<(), String> {
        let stored = tree.stored();
        let layout = self.shown_layout_mut()?;
        for key in ["state", "leader", "lastCard"] {
            layout[key] = stored[key].clone();
        }
        // Closing the focused card clears the focus: the workbench chooses no other card for it
        // (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
        if layout["focusedId"]
            .as_str()
            .is_some_and(|focused| closed.iter().any(|card| card == focused))
        {
            layout["focusedId"] = Value::Null;
        }
        Ok(())
    }

    /// focus_item runs `core.picker.focus {step}`: it gives the keyboard focus of the layer to the next item with step 1 and to the
    /// previous item with step -1, and wraps at the ends of the list, as the WAI-ARIA menu pattern defines Down Arrow and Up Arrow
    /// ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)). A window without an open layer is refused.
    fn focus_item(&mut self, step: i64) -> Result<Value, String> {
        let picker = self.picker.as_mut().ok_or("no menu is open")?;
        let count = picker.items.len() as i64;
        if let Some(at) = picker.focused() {
            picker.focus = Some((at as i64 + step).rem_euclid(count) as usize);
        }
        Ok(Value::Null)
    }

    /// pick_item runs `core.picker.pick {index}`: it closes the layer and runs the pick of its item index. A window without an open
    /// layer and an index that names no item are refused.
    fn pick_item(
        &mut self,
        index: i64,
        binder: &Binder,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let picker = self.picker.take().ok_or("no menu is open")?;
        let Some(item) = usize::try_from(index)
            // silent: an index that is no usize names no item and is refused below.
            .ok()
            .and_then(|index| picker.items.get(index))
        else {
            self.picker = Some(picker);
            return Err(format!("the menu has no item {index}"));
        };
        let (card, key) = (picker.card.as_str(), item.key.as_str());
        match picker.pick {
            Pick::Plugin(tool) => {
                let side = MENUS
                    .iter()
                    .find(|(_, known, ..)| *known == tool)
                    .and_then(|(.., side)| *side);
                // The items of a group menu send a new request for each press, so each press groups the card once
                // ([idempotency](../../../docs/spec/groups.md#idempotency)).
                let (command, params) = match (tool, side) {
                    ("add", _) => ("core.card.add-tab", json!({"card": card, "plugin": key})),
                    ("gx" | "gy", Some(side)) => (
                        "core.group.create",
                        json!({"card": card, "side": side, "plugin": key, "request": self.new_group_request()?}),
                    ),
                    (_, side) => (
                        "core.card.split",
                        json!({"card": card, "side": side, "plugin": key}),
                    ),
                };
                // The pick runs the command with the params that it builds, which the declared schema checks as it checks the
                // params of a request ([command parameters](../../../docs/spec/exposure.md#command-parameters)).
                if let Some(refusal) = declarations().params_refusal(command, &params) {
                    return Err(refusal);
                }
                self.card_command(command, &params, binder, plane)
            }
            Pick::Tool(toggles) => match key {
                // The item of a folded toggle runs the command of the toggle with its params.
                toggle if toggle.starts_with("overlay-") => {
                    let params = toggle["overlay-".len()..]
                        .parse::<usize>()
                        // silent: a toggle whose suffix is no number names no overlay and is refused below.
                        .ok()
                        .and_then(|index| toggles.get(index))
                        .ok_or_else(|| format!("the tool menu has no toggle {toggle}"))?;
                    self.run(ModelCommand::TabOverlay, params)
                }
                "leader" => self.lead(card, plane),
                "fullscreen" => {
                    let tree = self.plane_tree(plane)?;
                    self.toggle_fullscreen(&tree, card)
                }
                "close" => {
                    let tree = self.plane_tree(plane)?;
                    self.close_card(tree, card, binder)
                }
                // The close item of the tool menu of a folded group header opens the close menu of the group under ⋯, which opened
                // the tool menu.
                "group-menu" => {
                    let tree = self.plane_tree(plane)?;
                    let owner = self.group_owner(card);
                    let items = group_close_menu(
                        card,
                        self.shown_fullscreen(&tree).as_deref(),
                        owner.as_deref(),
                    )?;
                    let at = self
                        .anchor(binder, &tree, picker.anchor, card)
                        // default: a menu whose anchor is not drawn stays at the place where it opened.
                        .unwrap_or(picker.opened_at);
                    self.close_menu(card, picker.anchor, at, items);
                    Ok(Value::Null)
                }
                tool => {
                    let name = MENUS
                        .iter()
                        .find(|(_, known, ..)| *known == tool)
                        .map(|(_, tool, ..)| *tool)
                        .ok_or_else(|| format!("the tool menu has no tool {tool}"))?;
                    // The menu of a folded tool opens under ⋯, which opened the tool menu.
                    let tree = self.plane_tree(plane)?;
                    let at = self
                        .anchor(binder, &tree, picker.anchor, card)
                        // default: a menu whose anchor is not drawn stays at the place where it opened.
                        .unwrap_or(picker.opened_at);
                    self.plugin_menu(card, name, picker.anchor, at);
                    Ok(Value::Null)
                }
            },
            Pick::Tab => self.run(ModelCommand::TabSelect, &json!({"tab": key})),
            Pick::Unsaved { tab, then } => match (key, then) {
                // The removal that asked goes on to its next question, and closes the tab with the others when it proceeds.
                ("discard", Unsaved::Settle | Unsaved::Apply) => {
                    self.settled = Some(tab);
                    Ok(Value::Null)
                }
                ("discard", Unsaved::Card(closed)) => {
                    self.modified.remove(&tab);
                    let tree = self.plane_tree(plane)?;
                    self.close_card(tree, &closed, binder)
                }
                ("discard", Unsaved::Tab) => {
                    self.modified.remove(&tab);
                    self.close_tab(&tab, binder, plane)
                }
                // The shell runs the save command on the surface of the tab, and its answer runs what follows the save.
                ("save", then) => {
                    let command = self
                        .surface_plugin(&tab)
                        .and_then(|plugin| self.save_of(&plugin))
                        .ok_or_else(|| format!("surface {tab} has no save command"))?;
                    self.saving = Some(tab.clone());
                    self.surface_save = Some(SurfaceSave { tab, command, then });
                    Ok(Value::Null)
                }
                _ => Ok(Value::Null),
            },
            Pick::Group => match key {
                // Close group of an owned group closes its owner tab, which releases the group
                // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
                "close" => match self.group_owner(card) {
                    Some(owner) => self.close_tab(&owner, binder, plane),
                    None => {
                        let tree = self.plane_tree(plane)?;
                        self.close_card(tree, card, binder)
                    }
                },
                _ => self.dissolve_group(card, plane),
            },
            Pick::SpaceTab => {
                let (owner, tab) = key
                    .split_once('/')
                    .ok_or_else(|| format!("the space apps item {key} is no card/tab"))?;
                let tree = self.plane_tree(plane)?;
                let holds = card_data::tabs_of(&card_data_of(&tree, owner))
                    .iter()
                    .any(|held| held["id"] == tab);
                if !holds {
                    return Err(format!("no tab {tab} in card {owner}"));
                }
                self.run(ModelCommand::TabSelect, &json!({"tab": tab}))?;
                self.fullscreen = Some(owner.to_string());
                Ok(Value::Null)
            }
            // The shell runs the command of the item on the surface, through its view.
            Pick::Surface(surface) => {
                self.surface_pick = Some((surface, key.to_string()));
                Ok(Value::Null)
            }
        }
    }

    /// open_surface_menu opens the context menu of the surface surface of the plugin named name in the selection layer at the point
    /// at of the window: an item for each `(command, title)` of items, keyed by its command and named by its title, titled with the
    /// plugin name ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub fn open_surface_menu(
        &mut self,
        surface: &str,
        name: &str,
        items: &[(String, String)],
        at: Bounds<Pixels>,
    ) {
        self.picker = Some(Picker {
            title: name.to_string(),
            items: items
                .iter()
                .map(|(command, title)| LayerItem {
                    key: command.clone(),
                    name: title.clone(),
                    icon: None,
                    mark: String::new(),
                    active: false,
                    group: None,
                })
                .collect(),
            groups: Vec::new(),
            card: surface.to_string(),
            anchor: "core.surface.menu",
            start: true,
            opened_at: at,
            pick: Pick::Surface(surface.to_string()),
            focus: None,
        });
    }

    /// add_tab runs `core.card.add-tab {card, plugin, params}` on the shown space of the plane of the size plane: it adds a new tab of
    /// plugin with params as the last tab of the content card id, shows it and focuses the card, or adds a content card with the tab
    /// into the group card id at the right edge of its rectangle and focuses that card, and answers `{tab}`. A card that is no card of
    /// the plane, a fullscreen layout, an unknown plugin and params that the plugin does not declare are refused in the order of the
    /// page ([card commands on a group card](../../../docs/spec/groups.md#card-commands-on-a-group-card)).
    pub(crate) fn add_tab(
        &mut self,
        id: &str,
        plugin: &str,
        params: Option<&Value>,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let mut tree = self.plane_tree(plane)?;
        let group = tree.is_group(id);
        if !group {
            pane_card(&tree, id)?;
        }
        self.changeable(&tree, id)?;
        let tab = self.new_tab(plugin, params, self.source_origin(&tree, id))?;
        let held = tab["id"].clone();
        let focused = match group {
            true => {
                let born = tree.add(id)?;
                self.store_layout(&tree, &[])?;
                self.fill_card(&born, tab)?;
                born
            }
            false => {
                let layout = self.shown_layout_mut()?;
                let node = card_node_mut(&mut layout["state"]["root"], id)
                    .ok_or_else(|| format!("card {id} is not in the stored layout"))?;
                card_data::append_tab(&mut node["data"], tab);
                id.to_string()
            }
        };
        self.took_tab(&focused)?;
        Ok(json!({"tab": held}))
    }

    /// split_card runs `core.card.split {card, side, plugin}` on the shown space of the plane of the size plane: it puts a new content
    /// card with a new tab of plugin with params toward side of the card id, or beside the rectangle of the group card id in the level that holds
    /// it, focuses the new card and answers `{card, tab}`. A card that is no card of the plane, a fullscreen layout, an unknown plugin
    /// and a split that the layout refuses are refused in the order of the page ([splitting](../../../docs/spec/groups.md#splitting));
    /// the declared schema of the command refuses a side that is not left, right, top or bottom before the command runs, and the layout
    /// refuses it again in its split.
    pub(crate) fn split_card(
        &mut self,
        id: &str,
        side: &str,
        plugin: &str,
        params: Option<&Value>,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        let mut tree = self.plane_tree(plane)?;
        if !tree.is_group(id) {
            pane_card(&tree, id)?;
        }
        self.changeable(&tree, id)?;
        self.surface_plugin(plugin)?;
        let origin = self.source_origin(&tree, id);
        let born = tree.split(id, side)?;
        let tab = self.new_tab(plugin, params, origin)?;
        let held = tab["id"].clone();
        self.store_layout(&tree, &[])?;
        self.fill_card(&born, tab)?;
        self.took_tab(&born)?;
        Ok(json!({"card": born, "tab": held}))
    }

    /// create_group runs `core.group.create {card, side, plugin, params, request}` on the shown space of the plane of the size plane:
    /// it groups the content card or the group card with a new content card toward side that holds a new tab of plugin with params,
    /// focuses the new card and answers `{group, card, tab}`. Without request, a group of exactly the card and its neighbour toward side
    /// that holds a tab of plugin with params answers that group and changes nothing; with request, a request that the space answered
    /// answers its first answer and changes nothing. The refusals come in the order of [commands](../../../docs/spec/groups.md#commands)
    /// as the page checks them.
    fn create_group(
        &mut self,
        params: &Value,
        plane: Option<Size<Pixels>>,
    ) -> Result<Value, String> {
        const COMMAND: &str = "core.group.create";
        // card_command passes params that the declared schema took, which requires card, side and plugin as texts, so the error of
        // text reports a declaration that differs from this reading.
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{COMMAND}: the parameter {key} is no text"))
        };
        // A request that is no text of 1 to 128 characters is refused after the layout and the drawn minimum, and no answer is kept
        // under it.
        let request = match params.get("request") {
            None => None,
            Some(Value::String(request)) if (1..=128).contains(&request.chars().count()) => {
                Some(Ok(request.clone()))
            }
            Some(_) => Some(Err(REQUEST_REFUSAL.to_string())),
        };
        let space = self.shown_space_id()?;
        if let Some(Ok(request)) = &request
            && let Some(answer) = self
                .group_requests
                .get(&space)
                .and_then(|answers| answers.get(request))
        {
            return Ok(answer.clone());
        }
        let side = text("side")?;
        let (id, plugin) = (text("card")?, text("plugin")?);
        let mut tree = self.plane_tree(plane)?;
        if !tree.holds(&id) {
            return Err(self.out_of_layout(&id));
        }
        if is_place(&id) {
            return Err(format!(
                "card {id} is a window sidebar; a group holds content cards and group cards"
            ));
        }
        self.changeable(&tree, &id)?;
        if request.is_none()
            && let Some(answer) =
                self.created_group(&tree, &id, &side, &plugin, params.get("params"))?
        {
            return Ok(answer);
        }
        // The layout judges the group with a new card before the request and the plugin.
        tree.clone().create(&id, &side)?;
        let request = request.transpose()?;
        let tab = self.new_tab(
            &plugin,
            params.get("params"),
            self.source_origin(&tree, &id),
        )?;
        let held = tab["id"].clone();
        let (group, born) = tree.create(&id, &side)?;
        self.store_layout(&tree, &[])?;
        self.fill_card(&born, tab)?;
        self.took_tab(&born)?;
        let answer = json!({"group": group, "card": born, "tab": held});
        if let Some(request) = request {
            self.group_requests
                .entry(space)
                .or_default()
                .insert(request, answer.clone());
        }
        Ok(answer)
    }

    /// created_group returns the answer of a `core.group.create` that already stands: the card id is a member of a group card of
    /// exactly id and its neighbour toward side, a content card that holds a tab of plugin with params
    /// ([idempotency](../../../docs/spec/groups.md#idempotency)). An unknown plugin finds no group.
    fn created_group(
        &self,
        tree: &GroupTree,
        id: &str,
        side: &str,
        plugin: &str,
        params: Option<&Value>,
    ) -> Result<Option<Value>, String> {
        let Some(group) = tree.parent(id) else {
            return Ok(None);
        };
        let Ok(known) = self.surface_plugin(plugin) else {
            return Ok(None);
        };
        // default: a tab stored without params has the params null.
        let wanted = known.tab_params(params)?.unwrap_or(Value::Null);
        let members = tree.members(Some(&group));
        let Some(other) = members.iter().find(|member| *member != id) else {
            return Ok(None);
        };
        if members.len() != 2
            || tree.is_group(other)
            || tree.neighbour(id, side).as_ref() != Some(other)
        {
            return Ok(None);
        }
        let found = card_data::tabs_of(&card_data_of(tree, other))
            .into_iter()
            .find(|tab| {
                tab["plugin"] == plugin
                    // default: a tab stored without params has the params null.
                    && same_json(tab.get("params").unwrap_or(&Value::Null), &wanted)
            });
        Ok(found.map(|tab| json!({"group": group, "card": other, "tab": tab["id"]})))
    }

    /// surface_plugin returns the loaded plugin id with a surface, or `unknown plugin <id>`: a plugin without a surface has no tab.
    pub(crate) fn surface_plugin(&self, id: &str) -> Result<&LoadedPlugin, String> {
        self.plugins
            .iter()
            .find(|plugin| plugin.id == id && plugin.surface)
            .ok_or_else(|| format!("unknown plugin {id}"))
    }

    /// new_tab returns a new tab of the loaded plugin with a surface named plugin with params, checked against its `surface.params`:
    /// an id that no space of the workspace holds and no tab that the window closed held, the title Tab `<n>` with the number after the
    /// tab counter `named` of the shown layout, origin, the `{directory}` of its source tab, and no agent role
    /// ([tab origin](../../../docs/spec/projects.md#tab-origin)). The counter changes when the layout takes the tab.
    pub(crate) fn new_tab(
        &self,
        plugin: &str,
        params: Option<&Value>,
        origin: Value,
    ) -> Result<Value, String> {
        let checked = self.surface_plugin(plugin)?.tab_params(params)?;
        let mut held = Vec::new();
        for project in &self.projects {
            // silent: a project whose stored layout the window cannot read holds no tab that the window shows, as new_project
            // reads it.
            if let Ok(ids) = space_tab_ids(&project.record) {
                held.extend(ids);
            }
        }
        let id = issue_id(
            "tab-",
            &|id| held.iter().any(|known| known == id) || self.closed_tabs.contains(id),
            self.random,
        )?;
        let mut tab = json!({
            "id": id,
            "plugin": plugin,
            "title": format!("탭 {}", self.tabs_named()? + 1),
            "origin": origin,
            "role": null,
        });
        if let Some(checked) = checked {
            tab["params"] = checked;
        }
        Ok(tab)
    }

    /// tabs_named returns the tab counter `named` of the shown layout, 0 for a layout that stores none, and refuses a counter that
    /// is no count.
    fn tabs_named(&self) -> Result<u64, String> {
        let layout = self
            .opened()
            .and_then(|project| project.active_space())
            .map(|space| &space["layout"])
            .ok_or("no project is shown")?;
        match layout.get("named") {
            // default: a layout that stores no tab counter has named no tab.
            None => Ok(0),
            Some(named) => named
                .as_u64()
                .ok_or_else(|| format!("layout stores named {named}, which is not a count")),
        }
    }

    /// took_tab counts the new tab of the shown layout in its tab counter and focuses the card id that holds it.
    fn took_tab(&mut self, id: &str) -> Result<(), String> {
        let named = self.tabs_named()? + 1;
        let layout = self.shown_layout_mut()?;
        layout["named"] = json!(named);
        layout["focusedId"] = json!(id);
        Ok(())
    }

    /// fill_card stores tab as the only and active tab of the new content card id of the shown layout.
    pub(crate) fn fill_card(&mut self, id: &str, tab: Value) -> Result<(), String> {
        let layout = self.shown_layout_mut()?;
        let node = card_node_mut(&mut layout["state"]["root"], id)
            .ok_or_else(|| format!("card {id} is not in the stored layout"))?;
        let held = tab["id"].clone();
        node["data"] = json!({"tabs": [tab], "activeId": held});
        Ok(())
    }

    /// shown_space_id returns the id of the active space of the shown project.
    fn shown_space_id(&self) -> Result<String, String> {
        self.opened()
            .and_then(|project| project.active_space())
            .and_then(|space| space["id"].as_str())
            .map(str::to_string)
            .ok_or_else(|| "no project is shown".to_string())
    }

    /// new_group_request returns a request of `core.group.create` that the shown space has not answered, for one press of an item of
    /// a group menu.
    fn new_group_request(&self) -> Result<String, String> {
        let answered = self.group_requests.get(&self.shown_space_id()?);
        issue_id(
            "req-",
            &|id| answered.is_some_and(|answers| answers.contains_key(id)),
            self.random,
        )
    }

    /// tab_icon returns the asset path of the icon of the plugin of the stored tab tab, which an item of a tab draws, or None for a
    /// plugin that is not loaded, whose item keeps an empty icon slot
    /// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
    fn tab_icon(&self, tab: &Value) -> Option<String> {
        self.plugins
            .iter()
            .find(|plugin| tab["plugin"] == plugin.id.as_str())
            .and_then(|plugin| plugin.icon.as_deref())
            .map(plugin_icon)
    }

    /// picker_status returns the value of the status `core.picker`: whether a layer is open, its question, its items with their
    /// key, name, active state and heading, its headings with their id, name and depth, and the x of the icon and of the name of
    /// each heading and item from the left edge of the layer ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
    pub fn picker_status(&self) -> Result<Value, String> {
        let Some(picker) = &self.picker else {
            return Ok(json!({
                "open": false, "title": "", "focused": null, "items": [], "groups": [], "columns": {"groups": [], "items": []},
            }));
        };
        let applied = self
            .look()?
            .ok_or("the window has no look while a menu is open")?;
        let palette = applied.palette()?;
        let number =
            |name: &str| f64::from(f32::from(declarations().length(&format!("picker-{name}"))));
        let icon = f64::from(f32::from(palette.bw)) + number("outer-pad") + number("pad");
        let cell = number(if picker.groups.is_empty() {
            "icon"
        } else {
            "grouped-icon"
        });
        let column = |depth: usize| {
            let start = icon + depth as f64 * number("indent");
            json!({"icon": start, "name": start + cell + number("gap")})
        };
        let depth = |item: &LayerItem| item_depth(picker, item);
        Ok(json!({
            "open": true,
            "title": picker.title,
            "focused": picker.focused(),
            "items": picker.items.iter().map(|item| json!({
                "key": item.key, "name": item.name, "active": item.active, "group": item.group,
                "icon": item.icon.is_some(),
            })).collect::<Vec<_>>(),
            "groups": picker.groups.iter().map(|group| json!({
                "id": group.id, "name": group.name, "depth": group.depth,
            })).collect::<Vec<_>>(),
            "columns": {
                "groups": picker.groups.iter().map(|group| column(group.depth)).collect::<Vec<_>>(),
                "items": picker.items.iter().map(|item| column(depth(item))).collect::<Vec<_>>(),
            },
        }))
    }
}

/// layer draws the open selection layer of the window of height under its anchor in the last frame, or at the bounds where its
/// anchor stood when it opened, or None while no layer is open. Each item runs `core.picker.pick` with its index, and a press
/// outside the layer runs `core.picker.close`.
pub fn layer(
    draw: &Draw,
    anchor: Option<Bounds<Pixels>>,
    height: Pixels,
) -> Option<impl IntoElement> {
    let picker = draw.model.picker.as_ref()?;
    let grouped = !picker.groups.is_empty();
    let item = |(index, item): (usize, &LayerItem)| {
        PickerRow::Item(
            PickerItem {
                expose: "core.picker.item".into(),
                key: item.key.clone().into(),
                name: item.name.clone().into(),
                icon: item.icon.clone().map(Into::into),
                mark: item.mark.clone().into(),
                depth: item_depth(picker, item),
                grouped,
                active: item.active,
                focused: picker.focus == Some(index),
                keyboard: picker.focused() == Some(index),
            },
            draw.press("core.picker.pick", json!({ "index": index })),
        )
    };
    let items = picker.items.iter().enumerate();
    let rows: Vec<PickerRow> = match grouped {
        false => items.map(item).collect(),
        true => picker
            .groups
            .iter()
            .flat_map(|group| {
                let heading = PickerRow::Group {
                    depth: group.depth,
                    map: group.map.clone().into(),
                    name: group.name.clone().into(),
                };
                std::iter::once(heading).chain(
                    items
                        .clone()
                        .filter(|(_, item)| item.group.as_deref() == Some(group.id.as_str()))
                        .map(item),
                )
            })
            .collect(),
    };
    Some(picker_menu(
        draw.binder,
        &draw.look,
        draw.palette().r,
        PickerPlace::Below {
            // default: a menu whose anchor is not drawn stays at the place where it opened.
            anchor: anchor.unwrap_or(picker.opened_at),
            start: picker.start,
        },
        picker_size(grouped, height),
        draw.press("core.picker.close", json!({})),
        layer_keys(draw),
        picker.title.clone(),
        rows,
    ))
}

/// layer_keys returns the keys that the open layer takes while it holds the keyboard, each as a keystroke of GPUI with the press
/// of its command: the key of each workbench row of the shortcut table whose command is `core.picker.close` or `core.picker.focus`,
/// with the params of the row ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)). The declarations are part
/// of the build, and a test presses each key, so a key without a keystroke is a defect of the build.
fn layer_keys(draw: &Draw) -> Vec<(String, Press)> {
    declarations()
        .shortcuts()
        .iter()
        .filter(|row| {
            row.owner == "workbench"
                && matches!(
                    row.command.as_str(),
                    "core.picker.close" | "core.picker.focus"
                )
        })
        .map(|row| {
            let key = keystroke(&row.command, &row.key, MAC_KEYS).expect("shortcuts.json");
            let params = row.params.clone().map_or_else(|| json!({}), Value::Object);
            (key, draw.press(row.command.as_str(), params))
        })
        .collect()
}

/// item_icon returns the asset path of the declared icon name as an item of the picker draws it (`.picker__item svg` of the page
/// workbench): on the box 16, stroked at `icon-stroke`.
fn item_icon(name: &str) -> String {
    drawn_icon(name, "16", "icon-stroke")
}

/// item_depth returns the depth of item in picker: the depth of its heading in a layer of groups, and 0 otherwise.
fn item_depth(picker: &Picker, item: &LayerItem) -> usize {
    picker
        .groups
        .iter()
        .find(|group| item.group.as_deref() == Some(group.id.as_str()))
        .map_or(0, |group| group.depth)
}

/// same_json returns whether two JSON values are equal as `sameJson` of `@soksak/plugin-api` compares them: objects with the same
/// members in any order, lists with equal items in order, and numbers of the same value.
/// layout_held returns the refusal of a change of the layout of the card id while the card shown is fullscreen
/// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
pub(crate) fn layout_held(id: &str, shown: &str) -> String {
    format!(
        "card {id}: the layout does not change while card {shown} is fullscreen; restore the arrangement first"
    )
}

/// GroupCloseItem is an item of the close menu of a group card: its key in `core.picker`, its name from `cardTools` and whether it
/// draws an icon ([headers](../../../docs/spec/groups.md#headers)).
#[derive(Clone, Debug, PartialEq)]
pub struct GroupCloseItem {
    pub key: &'static str,
    pub name: String,
    pub icon: bool,
}

/// group_close_menu returns the items of the close menu of the group card id while the card fullscreen is fullscreen, None while none
/// is (`docs/spec/cases/group-close-menu.json`): Close group and Ungroup, neither with an icon, because both are actions of the one close
/// button of the header and no tool of a head stands for a dissolve; while a card is fullscreen, the refusal of the layout tools,
/// because every item changes the layout, as `groupCloseMenu` of `packages/workbench/group-cards.js` does. A group whose owner tab is
/// owner lists only Close group, which closes the owner tab ([owned groups](../../../docs/spec/groups.md#owned-groups)).
pub fn group_close_menu(
    id: &str,
    fullscreen: Option<&str>,
    owner: Option<&str>,
) -> Result<Vec<GroupCloseItem>, String> {
    if let Some(shown) = fullscreen {
        return Err(layout_held(id, shown));
    }
    let d = declarations();
    let mut items = vec![GroupCloseItem {
        key: "close",
        name: d.card_tool("group-close").to_string(),
        icon: false,
    }];
    if owner.is_none() {
        items.push(GroupCloseItem {
            key: "dissolve",
            name: d.card_tool("group-dissolve").to_string(),
            icon: false,
        });
    }
    Ok(items)
}

pub(crate) fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_json(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| same_json(value, other)))
        }
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

/// pane_card refuses an id that is no card of tree or that is a window sidebar.
fn pane_card(tree: &GroupTree, id: &str) -> Result<(), String> {
    if !tree.holds(id) || is_place(id) {
        return Err(format!("no card {id}"));
    }
    Ok(())
}

/// card_data_of returns the data of the content card id of tree, null for a card without data.
pub(crate) fn card_data_of(tree: &GroupTree, id: &str) -> Value {
    tree.grid()
        .card(id)
        .and_then(|cell| cell.data.clone())
        // default: a card without data has the data null.
        .unwrap_or(Value::Null)
}

/// holds_tabs returns whether the stored node is a content card with data or holds one, which the space apps list.
fn holds_tabs(node: &Value) -> bool {
    if let Some(kids) = node["kids"].as_array() {
        return kids.iter().any(|kid| holds_tabs(&kid["node"]));
    }
    if let Some(inner) = node.get("inner") {
        return holds_tabs(inner);
    }
    !node["data"].is_null() && node["card"].as_str().is_some_and(|id| !is_place(id))
}

/// sliced appends to order each content card with data under the stored node, under cuts cuts, in the order of the slicing tree
/// from the start of the plane, with the number of the cuts above it that hold two or more such cards (Sliced of the layout of
/// packages/workbench-mygo).
fn sliced(node: &Value, cuts: usize, order: &mut Vec<(String, usize)>) {
    if let Some(kids) = node["kids"].as_array() {
        let holding = kids.iter().filter(|kid| holds_tabs(&kid["node"])).count();
        let cuts = if holding > 1 { cuts + 1 } else { cuts };
        for kid in kids {
            sliced(&kid["node"], cuts, order);
        }
    } else if let Some(inner) = node.get("inner") {
        sliced(inner, cuts, order);
    } else if holds_tabs(node) {
        // default: a node that holds tabs is a card node, whose id the state reader requires as text.
        order.push((node["card"].as_str().unwrap_or_default().to_string(), cuts));
    }
}

/// node_ids returns the ids of the cards and the group cards under the stored node.
fn node_ids(node: &Value) -> Vec<String> {
    let own = node["card"]
        .as_str()
        .or(node["box"].as_str())
        .map(str::to_string);
    let inside = node["kids"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|kid| node_ids(&kid["node"]))
        // default: a node without inner holds no inner ids.
        .chain(node.get("inner").map(node_ids).unwrap_or_default());
    own.into_iter().chain(inside).collect()
}

/// card_node_mut returns the stored card node id under node.
pub(crate) fn card_node_mut<'a>(node: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    if node["card"] == id {
        return Some(node);
    }
    if node.get("inner").is_some() {
        return card_node_mut(&mut node["inner"], id);
    }
    node.get_mut("kids")?
        .as_array_mut()?
        .iter_mut()
        .find_map(|kid| card_node_mut(&mut kid["node"], id))
}

impl Model {
    /// card_state returns the state of the card that `core.card.get {card}` reads, its one query, from one walk of the group tree of
    /// the shown space on the plane of the size plane ([status and queries](../../../docs/spec/groups.md#status-and-queries)): a
    /// content card is `{card, activeTab, tabs, groups}` with its tabs in tab order as `{tab, plugin, status}`, whose status
    /// [Model::summarized] fills, and a group card is `{card, groups, focus, group: {name, level, leader, members}}`. A window sidebar
    /// is refused with `card <id> is a window sidebar`, and an id that is no card of the shown space with the refusal of a card
    /// outside the layout.
    pub fn card_state(&self, params: &Value, plane: Option<Size<Pixels>>) -> Result<Value, String> {
        // default: the declared schema of core.card.get requires card as a text, so a request without one is refused before it runs.
        let id = params["card"].as_str().unwrap_or_default();
        let tree = self.plane_tree(plane)?;
        if !tree.holds(id) {
            return Err(self.out_of_layout(id));
        }
        if is_place(id) {
            return Err(format!("card {id} is a window sidebar"));
        }
        // default: the walk meets each card that the tree holds, so a held card has a path.
        let groups = tree.path(id).unwrap_or_else(|| json!([]));
        if tree.is_group(id) {
            let focused = self
                .opened()
                .and_then(Project::active_space)
                .and_then(|space| space["layout"]["focusedId"].as_str());
            // default: the walk meets each card that the tree holds, so a held group card has a level.
            let level = tree.level(id).unwrap_or_default() + 1;
            return Ok(json!({
                "card": id,
                "groups": groups,
                "focus": group_focus(&tree, focused, id),
                "group": reported_group(&tree, id, level),
            }));
        }
        let data = card_data_of(&tree, id);
        let tabs: Vec<Value> = data["tabs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|tab| json!({"tab": tab["id"], "plugin": tab["plugin"], "status": {}}))
            .collect();
        Ok(json!({"card": id, "activeTab": data["activeId"], "tabs": tabs, "groups": groups}))
    }

    /// summarized fills the status of each tab of the card state state with the statuses that the plugin of the tab declares with
    /// `summary: true`, at the values that the view of the tab answered in its window snapshot, snapshots by tab id; a tab without a
    /// snapshot keeps the empty status, and a snapshot that the view refused fails with its refusal
    /// ([entry fields](../../../docs/spec/exposure.md#entry-fields)).
    pub fn summarized(
        &self,
        mut state: Value,
        snapshots: Vec<(String, Result<Value, String>)>,
    ) -> Result<Value, String> {
        let Some(tabs) = state["tabs"].as_array_mut() else {
            return Ok(state);
        };
        for (tab, snapshot) in snapshots {
            let snapshot = snapshot?;
            let Some(entry) = tabs.iter_mut().find(|entry| entry["tab"] == tab.as_str()) else {
                continue;
            };
            let summary = self.summary_statuses(entry["plugin"].as_str());
            let values: serde_json::Map<String, Value> = snapshot["status"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|item| {
                    let name = item["name"].as_str()?;
                    summary
                        .contains(&name)
                        .then(|| (name.to_string(), item["value"].clone()))
                })
                .collect();
            entry["status"] = Value::Object(values);
        }
        Ok(state)
    }

    /// summary_statuses returns the names of the statuses that the loaded plugin plugin declares with `summary: true`, none for a
    /// plugin that the window did not load.
    fn summary_statuses(&self, plugin: Option<&str>) -> Vec<&str> {
        self.plugins
            .iter()
            .filter(|loaded| Some(loaded.id.as_str()) == plugin)
            .flat_map(|loaded| {
                loaded
                    .exposes
                    .get("status")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
            })
            .filter(|status| status["summary"] == true)
            .filter_map(|status| status["name"].as_str())
            .collect()
    }
}

/// reported_group returns the group of the group card id of tree as `core.card.get` reports it, `{name, level, leader, members}`, whose
/// members of the level level are each content card by its id and each group card with its own group and card, in reading order.
fn reported_group(tree: &GroupTree, id: &str, level: usize) -> Value {
    let members: Vec<Value> = tree
        .ordered(tree.members(Some(id)))
        .into_iter()
        .map(|member| {
            if tree.is_group(&member) {
                let mut nested = reported_group(tree, &member, level + 1);
                nested["card"] = json!(member);
                nested
            } else {
                json!(member)
            }
        })
        .collect();
    json!({
        // default: a group card that the tree holds has a box, and a box without a stored name is named by the empty text.
        "name": tree.name(id).unwrap_or_default(),
        "level": level,
        // default: a level without a leader reports the empty leader, as the stored data of its box holds none.
        "leader": tree.leader(Some(id)).unwrap_or_default(),
        "members": members,
    })
}
